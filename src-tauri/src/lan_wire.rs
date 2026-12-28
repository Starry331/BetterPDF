// Local-only, invitation-pinned TLS collaboration. The host serializes edits.
use crate::lan_control::{Admission, Connections};
use crate::lan_outbox::{Outbox, Pending};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine as _};
use parking_lot::Mutex;
use rustls::{
    pki_types::{CertificateDer, PrivatePkcs8KeyDer, ServerName},
    ClientConfig, ClientConnection, RootCertStore, ServerConfig, ServerConnection, StreamOwned,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::VecDeque,
    fs::File,
    io::{Read, Write},
    net::{IpAddr, SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;
const MAX_FRAME: usize = 256 * 1024;
const MAX_PDF: u64 = 2 * 1024 * 1024 * 1024;
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub fn local_address(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => a.is_private() || a.is_loopback() || a.is_link_local(),
        IpAddr::V6(a) => {
            a.is_loopback()
                || (a.segments()[0] & 0xfe00 == 0xfc00)
                || (a.segments()[0] & 0xffc0 == 0xfe80)
        }
    }
}
fn send(s: &mut impl Write, v: &Value) -> Result<(), String> {
    let b = serde_json::to_vec(v).map_err(err)?;
    if b.len() > MAX_FRAME {
        return Err("Collaboration message is too large".into());
    }
    let mut packet = Vec::with_capacity(b.len() + 4);
    packet.extend_from_slice(&(b.len() as u32).to_be_bytes());
    packet.extend_from_slice(&b);
    s.write_all(&packet).map_err(err)?;
    s.flush().map_err(err)
}
fn receive(s: &mut impl Read) -> Result<Value, String> {
    let mut n = [0; 4];
    s.read_exact(&mut n).map_err(err)?;
    let len = u32::from_be_bytes(n) as usize;
    if len > MAX_FRAME {
        return Err("Collaboration message exceeds limit".into());
    }
    let mut b = vec![0; len];
    s.read_exact(&mut b).map_err(err)?;
    serde_json::from_slice(&b).map_err(err)
}
// Per-operation socket timeouts alone can be kept alive forever by a peer
// sending one byte at a time. Bound the entire handshake/request lifetime.
struct DeadlineSocket {
    socket: TcpStream,
    read_until: Instant,
    write_until: Instant,
}
impl DeadlineSocket {
    fn new(socket: TcpStream, read_budget: Duration) -> Self {
        let _ = socket.set_nodelay(true);
        let now = Instant::now();
        Self {
            socket,
            read_until: now + read_budget,
            write_until: now + Duration::from_secs(120),
        }
    }
    fn phase(&mut self, read: Duration, write: Duration) {
        let now = Instant::now();
        self.read_until = now + read;
        self.write_until = now + write;
    }
    fn remaining(until: Instant) -> std::io::Result<Duration> {
        until
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
            .ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "Collaboration deadline exceeded",
                )
            })
    }
}
impl Read for DeadlineSocket {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        self.socket
            .set_read_timeout(Some(Self::remaining(self.read_until)?))?;
        self.socket.read(b)
    }
}
impl Write for DeadlineSocket {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.socket
            .set_write_timeout(Some(Self::remaining(self.write_until)?))?;
        self.socket.write(b)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.socket.flush()
    }
}
trait ProtocolStream: Read + Write {
    fn transfer(&mut self);
}
impl ProtocolStream for StreamOwned<ServerConnection, DeadlineSocket> {
    fn transfer(&mut self) {
        self.sock
            .phase(Duration::from_secs(15), Duration::from_secs(120));
    }
}
fn authorized(candidate: Option<&str>, token: &str) -> bool {
    candidate
        .map(|v| bool::from(v.as_bytes().ct_eq(token.as_bytes())))
        .unwrap_or(false)
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Invitation {
    version: u8,
    address: String,
    token: String,
    certificate: String,
}
impl Invitation {
    fn encode(&self) -> Result<String, String> {
        Ok(format!(
            "bpdf-lan:{}",
            B64.encode(serde_json::to_vec(self).map_err(err)?)
        ))
    }
    fn decode(s: &str) -> Result<Self, String> {
        if s.len() > 16384 {
            return Err("Invalid invitation".into());
        }
        let b = B64
            .decode(
                s.trim()
                    .strip_prefix("bpdf-lan:")
                    .ok_or("Invalid invitation")?,
            )
            .map_err(err)?;
        let v: Self = serde_json::from_slice(&b).map_err(err)?;
        let address: SocketAddr = v.address.parse().map_err(err)?;
        if v.version != 1
            || !local_address(address.ip())
            || (v.token.len() != 64 || !v.token.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err("Only local network invitations are accepted".into());
        }
        Ok(v)
    }
}
/// The lease pins the immutable file until its final byte has been sent.
pub struct SharedFile {
    pub path: PathBuf,
    pub name: String,
    pub revision: u64,
    pub lease: Box<dyn Send>,
}
pub trait SharedDocument: Send + Sync + 'static {
    fn apply(&self, edit: Value, base: u64, stop: &Arc<AtomicBool>) -> Result<(), String>;
    /// None means the supplied revision is still current.
    fn capture(&self, known: Option<u64>) -> Result<Option<SharedFile>, String>;
}
struct Room {
    document: Arc<dyn SharedDocument>,
    token: String,
    stop: Arc<AtomicBool>,
    seen: Mutex<VecDeque<(String, [u8; 32])>>,
    hash: Mutex<Option<(u64, String)>>,
}
struct ConnectionSlot(Arc<AtomicUsize>);
impl Drop for ConnectionSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}
pub struct Host {
    pub invitation: String,
    pub stop: Arc<AtomicBool>,
    connections: Connections,
}
impl Drop for Host {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.connections.close();
    }
}
impl Host {
    pub fn listen(document: Arc<dyn SharedDocument>, bind: SocketAddr) -> Result<Self, String> {
        if !local_address(bind.ip()) {
            return Err("Select a private LAN IP address or localhost".into());
        }
        let key = rcgen::generate_simple_self_signed(vec!["bpdf.local".into()]).map_err(err)?;
        let cert = key.cert.der().clone();
        let private = PrivatePkcs8KeyDer::from(key.signing_key.serialize_der());
        let config = ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(vec![cert.clone()], private.into())
            .map_err(err)?;
        let listener = TcpListener::bind(bind).map_err(err)?;
        listener.set_nonblocking(true).map_err(err)?;
        let token = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let invitation = Invitation {
            version: 1,
            address: listener.local_addr().map_err(err)?.to_string(),
            token: token.clone(),
            certificate: B64.encode(cert),
        }
        .encode()?;
        let connections = Connections::default();
        let peers = connections.clone();
        let admission = Arc::new(Mutex::new(Admission::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let room = Arc::new(Room {
            document,
            token,
            stop: stop.clone(),
            seen: Mutex::new(VecDeque::new()),
            hash: Mutex::new(None),
        });
        let config = Arc::new(config);
        let active = Arc::new(AtomicUsize::new(0));
        thread::Builder::new()
            .name("bpdf-lan-listener".into())
            .spawn(move || {
                while !room.stop.load(Ordering::Acquire) {
                    match listener.accept() {
                        Ok((socket, peer)) => {
                            if !local_address(peer.ip())
                                || active.load(Ordering::Relaxed) >= 8
                                || !admission.lock().accept(peer.ip(), Instant::now())
                            {
                                continue;
                            }
                            let Ok(lease) = peers.attach(&socket) else {
                                continue;
                            };
                            let admission = admission.clone();
                            active.fetch_add(1, Ordering::Relaxed);
                            let room = room.clone();
                            let config = config.clone();
                            let slot = ConnectionSlot(active.clone());
                            let _ = thread::Builder::new().name("bpdf-lan-peer".into()).spawn(
                                move || {
                                    let _slot = slot;
                                    let _lease = lease;
                                    let _ = socket.set_nonblocking(false);
                                    let _ = socket.set_read_timeout(Some(Duration::from_secs(15)));
                                    let _ = socket.set_write_timeout(Some(Duration::from_secs(30)));
                                    if let Ok(conn) = ServerConnection::new(config) {
                                        let mut stream = StreamOwned::new(
                                            conn,
                                            DeadlineSocket::new(socket, Duration::from_secs(15)),
                                        );
                                        let result = (|| {
                                            stream.sock.phase(
                                                Duration::from_secs(10),
                                                Duration::from_secs(10),
                                            );
                                            while stream.conn.is_handshaking() {
                                                stream
                                                    .conn
                                                    .complete_io(&mut stream.sock)
                                                    .map_err(|_| "TLS handshake failed")?;
                                            }
                                            let mut window = Instant::now();
                                            for i in 0..4096 {
                                                // Bound authenticated traffic separately from new handshakes.
                                                if i % 64 == 0 && i > 0 {
                                                    if window.elapsed() < Duration::from_secs(1) {
                                                        return Err(
                                                            "Collaboration is busy; retry shortly"
                                                                .into(),
                                                        );
                                                    }
                                                    window = Instant::now();
                                                }
                                                stream.sock.phase(
                                                    Duration::from_secs(15),
                                                    Duration::from_secs(120),
                                                );
                                                let q = receive(&mut stream)?;
                                                let again = has(&q, "persistent-v1");
                                                serve(&room, &mut stream, q)?;
                                                if !again || room.stop.load(Ordering::Acquire) {
                                                    break;
                                                }
                                            }
                                            Ok::<(), String>(())
                                        })();
                                        if let Err(e) = result {
                                            #[cfg(test)]
                                            eprintln!("Server protocol error: {e}");
                                            if e == "Invitation expired or unauthorized" {
                                                admission
                                                    .lock()
                                                    .failed_auth(peer.ip(), Instant::now());
                                            }
                                            // Only serve() may answer a complete request.
                                            // Never append JSON to a partial PDF or send an
                                            // unsolicited rejection on an idle timeout.
                                        }
                                        stream.conn.send_close_notify();
                                        let _ = stream.flush();
                                    }
                                },
                            );
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(10))
                        }
                        Err(_) => break,
                    }
                }
            })
            .map_err(err)?;
        Ok(Self {
            invitation,
            stop,
            connections,
        })
    }
}
const CAPS: [&str; 5] = [
    "operation-ack-v1",
    "digest-trailer-v1",
    "errors-v1",
    "snapshot-sha256",
    "persistent-v1",
];
fn has(q: &Value, key: &str) -> bool {
    q["capabilities"]
        .as_array()
        .is_some_and(|a| a.iter().any(|x| x == key))
}
// Only this phase can reject an edit. After commit, transport or snapshot
// errors must leave the client's encrypted operation available for replay.
fn commit_request<'a>(room: &Room, q: &'a Value) -> Result<Option<&'a str>, String> {
    if !authorized(q["token"].as_str(), &room.token) || room.stop.load(Ordering::Acquire) {
        return Err("Invitation expired or unauthorized".into());
    }
    // No client-supplied paths reach the engine. Images must use the transfer workflow.
    let op = q["op"].as_str().unwrap_or("");
    let mut ack = None;
    if op == "edit" {
        let id = q["operationId"].as_str().ok_or("Missing operation ID")?;
        if uuid::Uuid::parse_str(id).is_err() {
            return Err("Invalid operation ID".into());
        }
        let fingerprint: [u8; 32] =
            Sha256::digest(serde_json::to_vec(&json!([q["revision"], q["edit"]])).map_err(err)?)
                .into();
        // Hold only the remote deduplication gate, not the document mutex, during processing.
        let mut seen = room
            .seen
            .try_lock_for(Duration::from_secs(2))
            .ok_or("Collaboration is busy; retry shortly")?;
        let previous = seen
            .iter()
            .find(|(key, _)| key == id)
            .map(|(_, hash)| *hash);
        if previous.is_some_and(|hash| hash != fingerprint) {
            return Err("Operation ID reused with different content".into());
        }
        if has(q, "operation-ack-v1") {
            ack = Some(id);
        }
        if previous.is_none() {
            let base = q["revision"].as_u64().ok_or("Invalid revision")?;
            let edit = q["edit"].clone();
            validate_edit(&edit)?;
            room.document.apply(edit, base, &room.stop)?;
            seen.push_back((id.into(), fingerprint));
            if seen.len() > 1024 {
                seen.pop_front();
            }
        }
    } else if op != "sync" {
        return Err("Unsupported collaboration operation".into());
    }
    Ok(ack)
}

fn serve(room: &Room, s: &mut impl ProtocolStream, q: Value) -> Result<(), String> {
    let ack = match commit_request(room, &q) {
        Ok(ack) => ack,
        Err(error) => {
            let mut reply = public_error(&error);
            if has(&q, "operation-ack-v1") {
                if let Some(id) = q["operationId"]
                    .as_str()
                    .filter(|v| uuid::Uuid::parse_str(v).is_ok())
                {
                    reply["rejectedOperationId"] = json!(id);
                }
            }
            let _ = send(s, &reply);
            return Err(error);
        }
    };
    let op = q["op"].as_str().unwrap_or("");
    let known = if op == "sync" {
        q["revision"].as_u64()
    } else {
        None
    };
    let Some(snapshot) = room.document.capture(known)? else {
        let revision = known.ok_or("Missing document revision")?;
        s.transfer();
        return send(
            s,
            &json!({"ok":true,"revision":revision,"unchanged":true,"capabilities":CAPS}),
        );
    };
    let revision = snapshot.revision;
    let mut file = File::open(&snapshot.path).map_err(err)?;
    let size = file.metadata().map_err(err)?.len();
    if size > MAX_PDF {
        return Err("Shared PDF exceeds 2 GB limit".into());
    }
    // Both endpoints must support trailing digests. Legacy peers expect a header.
    let hashes = has(&q, "snapshot-sha256");
    let cached = room.hash.lock().clone().filter(|(r, _)| *r == revision);
    let trailer = hashes && has(&q, "digest-trailer-v1") && cached.is_none();
    let digest = if !hashes || trailer {
        None
    } else if let Some((_, hash)) = cached {
        Some(hash)
    } else {
        let mut input = File::open(&snapshot.path).map_err(err)?;
        let hash = stream_file(&mut input, &mut std::io::sink(), size, room, true)?
            .ok_or("Missing digest")?;
        Some(hash)
    };
    s.transfer();
    send(
        s,
        &json!({"ok":true,"revision":revision,"name":snapshot.name,"bytes":size,
                 "sha256":digest,"digestTrailer":trailer,"capabilities":CAPS,"acceptedOperationId":ack}),
    )?;
    let streamed = stream_file(&mut file, s, size, room, trailer)?;
    if let Some(hash) = &streamed {
        s.write_all(hash.as_bytes()).map_err(err)?;
    }
    s.flush().map_err(err)?;
    if let Some(hash) = streamed.or(digest) {
        let mut cache = room.hash.lock();
        if cache.as_ref().is_none_or(|(rev, _)| *rev < revision) {
            *cache = Some((revision, hash));
        }
    }
    Ok(())
}

// A snapshot can be 2 GiB. Never buffer it or read past its advertised length.
fn stream_file(
    input: &mut File,
    out: &mut impl Write,
    mut remaining: u64,
    room: &Room,
    hash: bool,
) -> Result<Option<String>, String> {
    let mut hasher = hash.then(Sha256::new);
    let mut buffer = [0u8; 64 * 1024];
    while remaining > 0 {
        if room.stop.load(Ordering::Acquire) {
            return Err("Session ended".into());
        }
        let len = remaining.min(buffer.len() as u64) as usize;
        input
            .read_exact(&mut buffer[..len])
            .map_err(|_| "Incomplete snapshot")?;
        if let Some(h) = &mut hasher {
            h.update(&buffer[..len]);
        }
        out.write_all(&buffer[..len]).map_err(err)?;
        remaining -= len as u64;
    }
    Ok(hasher.map(|h| format!("{:x}", h.finalize())))
}
fn validate_edit(e: &Value) -> Result<(), String> {
    if !["text", "image", "highlight", "note", "ink", "widget"]
        .contains(&e["kind"].as_str().unwrap_or(""))
    {
        return Err("Unsupported edit".into());
    }
    if e.get("path").is_some() || e.get("input").is_some() || e.get("output").is_some() {
        return Err(
            "Remote file paths are not accepted. Insert or replace images on the host.".into(),
        );
    }
    if e["kind"] == "text"
        && !matches!(
            e["font"].as_str(),
            None | Some("__original__" | "Helvetica" | "Times-Roman" | "Courier" | "zh-Hans")
        )
    {
        return Err("Unsupported font".into());
    }
    Ok(())
}
struct Link {
    stream: StreamOwned<ClientConnection, DeadlineSocket>,
    _lease: crate::lan_control::SocketLease,
}
pub struct Client {
    link: Option<Link>,
    pub connections: Connections,
    pub draft: Option<(Value, u64)>,
    pub compatible: bool,
    invite: Invitation,
    config: Arc<ClientConfig>,
    pub revision: Option<u64>,
    pub pending: Option<Pending>,
    outbox: Option<Outbox>,
    restored_conflict: bool,
    cleanup_due: bool,
    require_ack: bool,
    require_digest: bool,
}
pub struct Snapshot {
    pub path: PathBuf,
    pub name: String,
    pub revision: u64,
}
impl Client {
    pub fn new(code: &str) -> Result<Self, String> {
        let invite = Invitation::decode(code)?;
        let der = B64.decode(&invite.certificate).map_err(err)?;
        let mut roots = RootCertStore::empty();
        roots.add(CertificateDer::from(der)).map_err(err)?;
        let config = ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth();
        Ok(Self {
            link: None,
            outbox: None,
            restored_conflict: false,
            cleanup_due: false,
            require_ack: false,
            require_digest: false,
            connections: Connections::default(),
            draft: None,
            compatible: true,
            invite,
            config: Arc::new(config),
            revision: None,
            pending: None,
        })
    }
    pub fn draft_status(&self) -> &'static str {
        if self.pending.is_some() {
            "pending"
        } else if self.draft.is_some() {
            "conflict"
        } else if self.cleanup_due {
            "cleanup"
        } else {
            "none"
        }
    }
    pub fn draft_text(&self) -> Option<String> {
        let edit = self
            .draft
            .as_ref()
            .map(|d| &d.0)
            .or_else(|| self.pending.as_ref().map(|p| &p.1))?;
        // Never put form values, file paths, or invitation data on the clipboard.
        if !matches!(edit["kind"].as_str(), Some("text" | "note")) {
            return None;
        }
        edit["text"].as_str().map(str::to_owned)
    }
    // Called only after TLS authentication and adoption of the first snapshot.
    pub fn resume_at(&mut self, root: &Path) -> Result<(), String> {
        let journal = Outbox::open(root, &self.invite.token, &self.invite.certificate)?;
        if let Some((pending, rejected)) = journal.load()? {
            validate_edit(&pending.1)?;
            if rejected {
                self.draft = Some((pending.1, pending.2));
                self.restored_conflict = true;
            } else {
                self.pending = Some(pending);
            }
        }
        self.outbox = Some(journal);
        Ok(())
    }
    pub fn exchange(
        &mut self,
        edit: Option<(Value, u64)>,
        cache: &Path,
    ) -> Result<Option<Snapshot>, String> {
        if self.connections.stopped() {
            return Err("Session ended".into());
        }
        // Never send a completed operation again to retry a local deletion.
        // Finish that deletion before another draft can replace the file.
        if self.cleanup_due {
            if let Some(outbox) = &self.outbox {
                outbox.clear().map_err(|_| {
                    "Edit confirmed. Cannot clear the saved operation. Check local storage."
                })?;
            }
            self.cleanup_due = false;
        }
        if self.restored_conflict {
            self.restored_conflict = false;
            return Err("COLLAB_CONFLICT: previous draft needs review".into());
        }
        let mut new_edit = None;
        if let Some((edit, base)) = edit {
            validate_edit(&edit)?;
            match &self.pending {
                Some((_, old, r)) if old != &edit || *r != base => {
                    return Err("Retry the pending edit first".into())
                }
                Some(_) => {}
                None => new_edit = Some((uuid::Uuid::new_v4().to_string(), edit, base)),
            }
        }
        let query = if let Some((id, e, r)) = new_edit.as_ref().or(self.pending.as_ref()) {
            json!({"op":"edit","edit":e,"revision":r,"operationId":id,"token":self.invite.token,"capabilities":CAPS})
        } else {
            json!({"op":"sync","revision":self.revision,"token":self.invite.token,"capabilities":CAPS})
        };
        if let Some(pending) = new_edit {
            if serde_json::to_vec(&query).map_err(err)?.len() > MAX_FRAME {
                return Err("Collaboration message is too large".into());
            }
            if let Some(outbox) = &self.outbox {
                outbox.save(&pending, false)?;
            }
            self.pending = Some(pending);
            self.restored_conflict = false;
            self.draft = None;
        }
        // Only replay a failed transport, never a protocol rejection. The exact same
        // operation ID and base revision survive a lost acknowledgement.
        // Legacy hosts may have already sent an unsolicited idle-timeout
        // reply. Use a fresh link for edits unless the peer binds replies to IDs.
        if self.pending.is_some() && !self.require_ack {
            self.link = None;
        }
        let (mut link, result) = match self.link.take() {
            Some(link) => {
                Self::ask(link, &query).or_else(|_| Self::ask(self.connect()?, &query))?
            }
            None => Self::ask(self.connect()?, &query)?,
        };
        let stream = &mut link.stream;
        self.compatible = !result["capabilities"]
            .as_array()
            .is_some_and(|values| values.iter().any(|v| v == "errors-v1"));
        if !result["ok"].is_boolean() {
            return Err("Invalid collaboration response. Local changes retained.".into());
        }
        // Capabilities are optional for older hosts, but once negotiated they
        // must not disappear after a transport retry within the same room.
        let supports_ack = has(&result, "operation-ack-v1");
        let hashes = has(&result, "snapshot-sha256");
        if (self.require_ack && !supports_ack) || (self.require_digest && !hashes) {
            return Err("Collaboration capabilities changed. Local changes retained.".into());
        }
        if result["ok"] == false {
            if supports_ack
                && self.pending.as_ref().is_some_and(|(id, _, _)| {
                    result["rejectedOperationId"].as_str() != Some(id.as_str())
                })
            {
                return Err("Unrelated collaboration rejection. Draft retained.".into());
            }
            return Err(self.rejected(&result));
        }
        if supports_ack {
            let expected = self.pending.as_ref().map(|(id, _, _)| id.as_str());
            if result["acceptedOperationId"].as_str() != expected {
                return Err("Unexpected collaboration acknowledgement. Draft retained.".into());
            }
        }
        self.require_ack |= supports_ack;
        self.require_digest |= hashes;
        if result["unchanged"] == true {
            if self.pending.is_some()
                || self.revision.is_none()
                || result["revision"].as_u64() != self.revision
            {
                return Err("Unexpected unchanged snapshot".into());
            }
            if has(&result, "persistent-v1") {
                self.link = Some(link)
            }
            return Ok(None);
        }
        let size = result["bytes"]
            .as_u64()
            .filter(|n| (1..=MAX_PDF).contains(n))
            .ok_or("Invalid snapshot size")?;
        let revision = result["revision"].as_u64().ok_or("Invalid revision")?;
        if self.revision.is_some_and(|current| revision < current) {
            return Err("Older snapshot rejected".into());
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|(_, _, base)| revision <= *base)
        {
            return Err("Unconfirmed edit revision. Draft retained.".into());
        }
        let expected = result["sha256"].as_str();
        let trailer = result["digestTrailer"] == true;
        if trailer && (!hashes || !has(&result, "digest-trailer-v1") || expected.is_some()) {
            return Err("Invalid snapshot framing".into());
        }
        if hashes
            && !trailer
            && !expected.is_some_and(|value| {
                value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
            })
        {
            return Err("Missing snapshot checksum; local document retained".into());
        }
        stream
            .sock
            .phase(Duration::from_secs(120), Duration::from_secs(15));
        let mut temp = tempfile::NamedTempFile::new_in(cache).map_err(err)?;
        receive_body(stream, &mut temp, size, expected, trailer)?;
        if self.connections.stopped() {
            return Err("Session ended".into());
        }
        temp.as_file_mut()
            .sync_all()
            .map_err(|_| "Cannot save the shared document. Check local storage.")?;
        let path = cache.join(format!("shared-{}.pdf", uuid::Uuid::new_v4()));
        temp.persist_noclobber(&path).map_err(err)?;
        if has(&result, "persistent-v1") {
            self.link = Some(link)
        }
        // Revision advances only when the caller has validated and adopted the snapshot.
        Ok(Some(Snapshot {
            path,
            name: result["name"]
                .as_str()
                .unwrap_or("Shared.pdf")
                .chars()
                .filter(|c| !c.is_control() && *c != '/' && *c != '\\')
                .take(200)
                .collect(),
            revision,
        }))
    }
    fn ask(mut link: Link, query: &Value) -> Result<(Link, Value), String> {
        let stream = &mut link.stream;
        let timeout = if query["op"] == "sync" { 10 } else { 120 };
        stream
            .sock
            .phase(Duration::from_secs(timeout), Duration::from_secs(10));
        send(stream, query)?;
        let reply = receive(stream).map_err(|e| format!("Snapshot header: {e}"))?;
        Ok((link, reply))
    }
    fn connect(&self) -> Result<Link, String> {
        if self.connections.stopped() {
            return Err("Session ended".into());
        }
        let address: SocketAddr = self.invite.address.parse().map_err(err)?;
        let socket = TcpStream::connect_timeout(&address, Duration::from_secs(5)).map_err(err)?;
        socket
            .set_read_timeout(Some(Duration::from_secs(120)))
            .map_err(err)?;
        socket
            .set_write_timeout(Some(Duration::from_secs(30)))
            .map_err(err)?;
        let _connection = self.connections.attach(&socket)?;
        let conn = ClientConnection::new(
            self.config.clone(),
            ServerName::try_from("bpdf.local").map_err(err)?,
        )
        .map_err(err)?;
        let mut stream =
            StreamOwned::new(conn, DeadlineSocket::new(socket, Duration::from_secs(120)));
        stream
            .sock
            .phase(Duration::from_secs(10), Duration::from_secs(10));
        while stream.conn.is_handshaking() {
            stream
                .conn
                .complete_io(&mut stream.sock)
                .map_err(|_| "TLS handshake failed")?;
        }
        Ok(Link {
            stream,
            _lease: _connection,
        })
    }
    fn rejected(&mut self, result: &Value) -> String {
        let message = result["error"]
            .as_str()
            .unwrap_or("Collaboration request failed");
        let permanent = result["retryable"] == false
            || message.starts_with("COLLAB_CONFLICT:")
            || matches!(
                message,
                "Invitation expired or unauthorized"
                    | "Session ended"
                    | "Operation ID reused with different content"
            );
        if permanent {
            if let Some(pending) = self.pending.take() {
                self.draft = Some((pending.1.clone(), pending.2));
                if let Some(outbox) = &self.outbox {
                    if outbox.save(&pending, true).is_err() {
                        return "COLLAB_CONFLICT: cannot save rejected draft".into();
                    }
                }
            }
        }
        // A remote peer cannot supply arbitrary text to the local UI or logs.
        if message.starts_with("COLLAB_CONFLICT:") || result["errorCode"] == "CONFLICT" {
            return "COLLAB_CONFLICT: review your draft against the latest document".into();
        }
        match result["errorCode"].as_str() {
            Some("INVALID_OPERATION") => "Operation ID reused with different content. Review the saved draft.",
            Some("BUSY") => "Collaboration is busy; retry shortly",
            Some("UNAUTHORIZED" | "CLOSED") => "Invitation expired or session ended",
            Some("TEXT_OVERFLOW") => "TEXT_OVERFLOW: adjust the text area or font size",
            Some("FONT_SYNC") => "FONT_SYNC: choose a replacement font",
            _ => "Collaboration request failed; local document retained",
        }
        .into()
    }
    pub fn accepted(&mut self, revision: u64) {
        self.revision = Some(revision);
        if self.pending.take().is_some() {
            if let Some(outbox) = &self.outbox {
                self.cleanup_due = outbox.clear().is_err();
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transient_and_legacy_errors_preserve_operation_identity() {
        let certificate = rcgen::generate_simple_self_signed(vec!["bpdf.local".into()]).unwrap();
        let invite = Invitation {
            version: 1,
            address: "127.0.0.1:1".into(),
            token: "a".repeat(64),
            certificate: B64.encode(certificate.cert.der()),
        };
        let mut client = Client::new(&invite.encode().unwrap()).unwrap();
        let pending = (
            uuid::Uuid::new_v4().to_string(),
            json!({"kind":"note","text":"draft"}),
            4,
        );
        client.pending = Some(pending.clone());
        client.rejected(&public_error("Collaboration is busy; retry shortly"));
        assert_eq!(client.pending, Some(pending.clone()));
        client.rejected(&json!({"ok":false,"error":"Unknown legacy failure"}));
        assert_eq!(client.pending, Some(pending.clone()));
        client.rejected(&public_error("COLLAB_CONFLICT: changed"));
        assert!(client.pending.is_none());
        assert_eq!(client.draft, Some((pending.1, 4)));
    }
    #[test]
    fn network_errors_do_not_expose_worker_messages() {
        let result =
            public_error("Failed opening /Users/private/password.txt: SECRET_DOCUMENT_CONTENT");
        assert!(!result.to_string().contains("private"));
        assert!(!result.to_string().contains("SECRET"));
        assert_eq!(result["errorCode"], "PROCESSING_FAILED");
    }
    #[test]
    fn snapshot_checksum_rejects_corruption_and_legacy_streams_remain_compatible() {
        let bytes = b"shared document";
        let hash = format!("{:x}", Sha256::digest(bytes));
        let mut output = Vec::new();
        receive_snapshot(
            &mut &bytes[..],
            &mut output,
            bytes.len() as u64,
            Some(&hash),
        )
        .unwrap();
        assert_eq!(output, bytes);
        assert!(receive_snapshot(
            &mut &bytes[..],
            &mut Vec::new(),
            bytes.len() as u64,
            Some(&"0".repeat(64))
        )
        .is_err());
        assert!(receive_snapshot(
            &mut &bytes[..],
            &mut Vec::new(),
            bytes.len() as u64 + 1,
            None
        )
        .is_err());
        receive_snapshot(&mut &bytes[..], &mut Vec::new(), bytes.len() as u64, None).unwrap();
    }
    #[test]
    fn authentication_rejects_wrong_lengths_and_content() {
        let token = "a".repeat(64);
        assert!(authorized(Some(&token), &token));
        assert!(!authorized(None, &token));
        assert!(!authorized(Some("a"), &token));
        assert!(!authorized(Some(&"b".repeat(64)), &token));
    }
    #[test]
    fn expired_deadline_rejects_io_without_waiting_for_peer() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let socket = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (_peer, _) = listener.accept().unwrap();
        let mut socket = DeadlineSocket::new(socket, Duration::ZERO);
        let now = Instant::now();
        assert_eq!(
            socket.read(&mut [0; 1]).unwrap_err().kind(),
            std::io::ErrorKind::TimedOut
        );
        assert!(now.elapsed() < Duration::from_secs(1));
        socket.write_until = Instant::now();
        assert_eq!(
            socket.write(b"x").unwrap_err().kind(),
            std::io::ErrorKind::TimedOut
        );
        socket.phase(Duration::from_secs(15), Duration::from_secs(120));
        assert!(socket.write_until > socket.read_until);
        assert_eq!(socket.write(b"x").unwrap(), 1);
    }
    #[test]
    fn framing_is_bounded() {
        let mut b = &(MAX_FRAME as u32 + 1).to_be_bytes()[..];
        assert!(receive(&mut b).is_err());
        let mut buf = vec![];
        send(&mut buf, &json!({"ok":true})).unwrap();
        assert_eq!(receive(&mut &buf[..]).unwrap()["ok"], true);
    }
    #[test]
    fn local_only_and_paths_rejected() {
        assert!(local_address("192.168.1.2".parse().unwrap()));
        assert!(!local_address("8.8.8.8".parse().unwrap()));
        assert!(validate_edit(&json!({"kind":"image","path":"/private/file"})).is_err());
    }
}

// Wire errors must not disclose filesystem paths, engine stderr or document contents.
fn public_error(error: &str) -> Value {
    let (code, message, retryable) = if error.starts_with("COLLAB_CONFLICT:") {
        (
            "CONFLICT",
            "COLLAB_CONFLICT: document changed; refresh before applying your edit",
            false,
        )
    } else if error == "Collaboration is busy; retry shortly" {
        ("BUSY", error, true)
    } else if error == "Invitation expired or unauthorized" {
        ("UNAUTHORIZED", error, false)
    } else if error == "Session ended" || error == "CANCELLED" {
        ("CLOSED", "Session ended", false)
    } else if error == "Operation ID reused with different content" {
        ("INVALID_OPERATION", error, false)
    } else if error.contains("TEXT_OVERFLOW") {
        (
            "TEXT_OVERFLOW",
            "TEXT_OVERFLOW: adjust the text area or font size",
            false,
        )
    } else if error.contains("FONT_SYNC") {
        ("FONT_SYNC", "FONT_SYNC: choose a replacement font", false)
    } else {
        (
            "PROCESSING_FAILED",
            "Document operation failed; local changes retained",
            false,
        )
    };
    json!({"ok":false,"error":message,"errorCode":code,"retryable":retryable,"capabilities":CAPS})
}

#[cfg(test)]
fn receive_snapshot(
    reader: &mut impl Read,
    writer: &mut impl Write,
    size: u64,
    expected: Option<&str>,
) -> Result<(), String> {
    receive_body(reader, writer, size, expected, false)
}
fn receive_body(
    reader: &mut impl Read,
    writer: &mut impl Write,
    size: u64,
    expected: Option<&str>,
    trailer: bool,
) -> Result<(), String> {
    let mut remaining = size;
    let mut hash = Sha256::new();
    let mut buffer = [0; 64 * 1024];
    while remaining > 0 {
        let capacity = remaining.min(buffer.len() as u64) as usize;
        let count = reader
            .read(&mut buffer[..capacity])
            .map_err(|_| "Snapshot transfer interrupted; local document retained")?;
        if count == 0 {
            return Err("Incomplete transfer; local document retained".into());
        }
        writer
            .write_all(&buffer[..count])
            .map_err(|_| "Could not store snapshot; local document retained")?;
        hash.update(&buffer[..count]);
        remaining -= count as u64;
    }
    let mut suffix = [0u8; 64];
    let expected = if trailer {
        reader
            .read_exact(&mut suffix)
            .map_err(|_| "Missing snapshot checksum")?;
        Some(std::str::from_utf8(&suffix).map_err(|_| "Invalid snapshot checksum")?)
    } else {
        expected
    };
    if let Some(expected) = expected {
        let actual = format!("{:x}", hash.finalize());
        if !bool::from(
            actual
                .as_bytes()
                .ct_eq(expected.to_ascii_lowercase().as_bytes()),
        ) {
            return Err("Snapshot checksum mismatch; local document retained".into());
        }
    }
    Ok(())
}
