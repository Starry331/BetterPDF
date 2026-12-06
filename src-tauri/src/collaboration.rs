//! Local-only, invitation-pinned TLS collaboration. The host serializes edits.
use crate::{documents::Session,engine::{Engine}};
use crate::lan_control::{Connections,Admission};
use base64::{Engine as _,engine::general_purpose::URL_SAFE_NO_PAD as B64};
use parking_lot::Mutex;
use rustls::{ClientConfig,ClientConnection,RootCertStore,ServerConfig,ServerConnection,StreamOwned,pki_types::{CertificateDer,PrivatePkcs8KeyDer,ServerName}};
use serde::{Deserialize,Serialize};
use serde_json::{Value,json};
use sha2::{Digest,Sha256};
use subtle::ConstantTimeEq;
use std::{collections::VecDeque,fs::File,io::{Read,Write},net::{IpAddr,SocketAddr,TcpListener,TcpStream},path::{Path,PathBuf},sync::{Arc,atomic::{AtomicBool,AtomicUsize,Ordering}},thread,time::{Duration,Instant}};
const MAX_FRAME:usize=256*1024;
const MAX_PDF:u64=2*1024*1024*1024;
fn err(e:impl std::fmt::Display)->String{e.to_string()}
pub fn local_address(ip:IpAddr)->bool{match ip{IpAddr::V4(a)=>a.is_private()||a.is_loopback()||a.is_link_local(),IpAddr::V6(a)=>a.is_loopback()||(a.segments()[0]&0xfe00==0xfc00)||(a.segments()[0]&0xffc0==0xfe80)}}
fn send(s:&mut impl Write,v:&Value)->Result<(),String>{let b=serde_json::to_vec(v).map_err(err)?;if b.len()>MAX_FRAME{return Err("Collaboration message is too large".into())}s.write_all(&(b.len()as u32).to_be_bytes()).map_err(err)?;s.write_all(&b).map_err(err)?;s.flush().map_err(err)}
fn receive(s:&mut impl Read)->Result<Value,String>{let mut n=[0;4];s.read_exact(&mut n).map_err(err)?;let len=u32::from_be_bytes(n)as usize;if len>MAX_FRAME{return Err("Collaboration message exceeds limit".into())}let mut b=vec![0;len];s.read_exact(&mut b).map_err(err)?;serde_json::from_slice(&b).map_err(err)}
// Per-operation socket timeouts alone can be kept alive forever by a peer
// sending one byte at a time. Bound the entire handshake/request lifetime.
struct DeadlineSocket { socket:TcpStream, read_until:Instant, write_until:Instant }
impl DeadlineSocket {
 fn new(socket:TcpStream,read_budget:Duration)->Self{let _=socket.set_nodelay(true);let now=Instant::now();Self{socket,read_until:now+read_budget,write_until:now+Duration::from_secs(120)}}
 fn phase(&mut self,read:Duration,write:Duration){let now=Instant::now();self.read_until=now+read;self.write_until=now+write;}
 fn remaining(until:Instant)->std::io::Result<Duration>{until.checked_duration_since(Instant::now()).filter(|d|!d.is_zero()).ok_or_else(||std::io::Error::new(std::io::ErrorKind::TimedOut,"Collaboration deadline exceeded"))}
}
impl Read for DeadlineSocket {
 fn read(&mut self,b:&mut[u8])->std::io::Result<usize>{self.socket.set_read_timeout(Some(Self::remaining(self.read_until)?))?;self.socket.read(b)}
}
impl Write for DeadlineSocket {
 fn write(&mut self,b:&[u8])->std::io::Result<usize>{self.socket.set_write_timeout(Some(Self::remaining(self.write_until)?))?;self.socket.write(b)}
 fn flush(&mut self)->std::io::Result<()>{self.socket.flush()}
}
trait ProtocolStream:Read+Write{fn transfer(&mut self);}
impl ProtocolStream for StreamOwned<ServerConnection,DeadlineSocket>{fn transfer(&mut self){self.sock.phase(Duration::from_secs(15),Duration::from_secs(120));}}
fn authorized(candidate:Option<&str>,token:&str)->bool{candidate.map(|v|bool::from(v.as_bytes().ct_eq(token.as_bytes()))).unwrap_or(false)}
#[derive(Clone,Serialize,Deserialize)]
pub struct Invitation{version:u8,address:String,token:String,certificate:String}
impl Invitation{
 fn encode(&self)->Result<String,String>{Ok(format!("bpdf-lan:{}",B64.encode(serde_json::to_vec(self).map_err(err)?)))}
 fn decode(s:&str)->Result<Self,String>{if s.len()>16384{return Err("Invalid invitation".into())}let b=B64.decode(s.trim().strip_prefix("bpdf-lan:").ok_or("Invalid invitation")?).map_err(err)?;let v:Self=serde_json::from_slice(&b).map_err(err)?;let address:SocketAddr=v.address.parse().map_err(err)?;if v.version!=1||!local_address(address.ip())||(v.token.len()!=64||!v.token.bytes().all(|b|b.is_ascii_hexdigit())){return Err("Only local network invitations are accepted".into())}Ok(v)}
}
struct Room{session:Arc<Mutex<Session>>,engine:Engine,token:String,stop:Arc<AtomicBool>,seen:Mutex<VecDeque<(String,[u8;32])>>,hash:Mutex<Option<(u64,String)>>}
struct ConnectionSlot(Arc<AtomicUsize>);
impl Drop for ConnectionSlot{fn drop(&mut self){self.0.fetch_sub(1,Ordering::Relaxed);}}
pub struct Host{pub invitation:String,pub stop:Arc<AtomicBool>,connections:Connections}
impl Drop for Host{fn drop(&mut self){self.stop.store(true,Ordering::Release);self.connections.close();}}
impl Host{
 pub fn start(session:Arc<Mutex<Session>>,engine:Engine,bind:SocketAddr)->Result<Self,String>{
  if !local_address(bind.ip()){return Err("Select a private LAN IP address or localhost".into())}
  let key=rcgen::generate_simple_self_signed(vec!["bpdf.local".into()]).map_err(err)?;
  let cert=key.cert.der().clone();let private=PrivatePkcs8KeyDer::from(key.signing_key.serialize_der());
  let config=ServerConfig::builder().with_no_client_auth().with_single_cert(vec![cert.clone()],private.into()).map_err(err)?;
  let listener=TcpListener::bind(bind).map_err(err)?;listener.set_nonblocking(true).map_err(err)?;
  let token=format!("{}{}",uuid::Uuid::new_v4().simple(),uuid::Uuid::new_v4().simple());
  let invitation=Invitation{version:1,address:listener.local_addr().map_err(err)?.to_string(),token:token.clone(),certificate:B64.encode(cert)}.encode()?;
  let connections=Connections::default();let peers=connections.clone();let admission=Arc::new(Mutex::new(Admission::default()));
  let stop=Arc::new(AtomicBool::new(false));let room=Arc::new(Room{session,engine,token,stop:stop.clone(),seen:Mutex::new(VecDeque::new()),hash:Mutex::new(None)});let config=Arc::new(config);let active=Arc::new(AtomicUsize::new(0));
  thread::Builder::new().name("bpdf-lan-listener".into()).spawn(move||{while !room.stop.load(Ordering::Acquire){match listener.accept(){Ok((socket,peer))=>{
   if !local_address(peer.ip())||active.load(Ordering::Relaxed)>=8||!admission.lock().accept(peer.ip(),Instant::now()){continue}
   let Ok(lease)=peers.attach(&socket)else{continue};let admission=admission.clone();active.fetch_add(1,Ordering::Relaxed);let room=room.clone();let config=config.clone();let slot=ConnectionSlot(active.clone());let _=thread::Builder::new().name("bpdf-lan-peer".into()).spawn(move||{let _slot=slot;let _lease=lease;let _=socket.set_nonblocking(false);let _=socket.set_read_timeout(Some(Duration::from_secs(15)));let _=socket.set_write_timeout(Some(Duration::from_secs(30)));if let Ok(conn)=ServerConnection::new(config){let mut stream=StreamOwned::new(conn,DeadlineSocket::new(socket,Duration::from_secs(15)));let result=(||{stream.sock.phase(Duration::from_secs(10),Duration::from_secs(10));while stream.conn.is_handshaking(){stream.conn.complete_io(&mut stream.sock).map_err(|_|"TLS handshake failed")?;}stream.sock.phase(Duration::from_secs(15),Duration::from_secs(120));serve(&room,&mut stream)})();if let Err(e)=result{#[cfg(test)] eprintln!("Server protocol error: {e}");if e=="Invitation expired or unauthorized"{admission.lock().failed_auth(peer.ip(),Instant::now());}let _=send(&mut stream,&public_error(&e));}stream.conn.send_close_notify();let _=stream.flush();}});
  },Err(e) if e.kind()==std::io::ErrorKind::WouldBlock=>thread::sleep(Duration::from_millis(40)),Err(_)=>break}}}).map_err(err)?;
  Ok(Self{invitation,stop,connections})
 }
}
fn serve(room:&Room,s:&mut impl ProtocolStream)->Result<(),String>{
 let q=receive(s)?;if !authorized(q["token"].as_str(),&room.token)||room.stop.load(Ordering::Acquire){return Err("Invitation expired or unauthorized".into())}
 // No client-supplied paths reach the engine. Images must use the transfer workflow.
 let op=q["op"].as_str().unwrap_or("");
 if op=="edit"{
  let id=q["operationId"].as_str().ok_or("Missing operation ID")?;
  if uuid::Uuid::parse_str(id).is_err(){return Err("Invalid operation ID".into())}
  let fingerprint:[u8;32]=Sha256::digest(serde_json::to_vec(&json!([q["revision"],q["edit"]])).map_err(err)?).into();
  // Hold only the remote deduplication gate, not the document mutex, during processing.
  let mut seen=room.seen.try_lock_for(Duration::from_secs(2)).ok_or("Collaboration is busy; retry shortly")?;
  let previous=seen.iter().find(|(key,_)|key==id).map(|(_,hash)|*hash);
  if previous.is_some_and(|hash|hash!=fingerprint){return Err("Operation ID reused with different content".into())}
  if previous.is_none(){
   let base=q["revision"].as_u64().ok_or("Invalid revision")?;let edit=q["edit"].clone();validate_edit(&edit)?;
   crate::documents::apply_edit(&room.session,&room.engine,edit,Some(base),&room.stop)?;
   seen.push_back((id.into(),fingerprint));if seen.len()>1024{seen.pop_front();}
  }
 }else if op!="sync"{return Err("Unsupported collaboration operation".into())}
 let session=room.session.try_lock_for(Duration::from_secs(2)).ok_or("Collaboration is busy; retry shortly")?;
 let revision=session.view.revision;
 if op=="sync"&&q["revision"].as_u64()==Some(revision){drop(session);s.transfer();return send(s,&json!({"ok":true,"revision":revision,"unchanged":true,"capabilities":["errors-v1","snapshot-sha256"]}))}
 let snapshot=session.snapshot(None)?;drop(session);
 let mut file=File::open(&snapshot.path).map_err(err)?;let size=file.metadata().map_err(err)?.len();if size>MAX_PDF{return Err("Shared PDF exceeds 2 GB limit".into())}
 let digest=if q["capabilities"].as_array().is_some_and(|values|values.iter().any(|v|v=="snapshot-sha256")){
  let cached=room.hash.lock().clone();
  if let Some((_,hash))=cached.filter(|(r,_)|*r==revision){Some(hash)}else{
   let mut hasher=Sha256::new();let mut buffer=[0;64*1024];let mut input=File::open(&snapshot.path).map_err(err)?;
   loop{if room.stop.load(Ordering::Acquire){return Err("Session ended".into())}let count=input.read(&mut buffer).map_err(err)?;if count==0{break}hasher.update(&buffer[..count]);}
   let hash=format!("{:x}",hasher.finalize());*room.hash.lock()=Some((revision,hash.clone()));Some(hash)
  }
 }else{None};
 s.transfer();send(s,&json!({"ok":true,"revision":revision,"name":snapshot.view.name,"bytes":size,"sha256":digest,"capabilities":["errors-v1","snapshot-sha256"]}))?;
 let mut chunk=[0u8;64*1024];loop{if room.stop.load(Ordering::Acquire){return Err("Session ended".into())}let n=file.read(&mut chunk).map_err(err)?;if n==0{break}s.write_all(&chunk[..n]).map_err(err)?;}s.flush().map_err(err)
}
fn validate_edit(e:&Value)->Result<(),String>{
 if !["text","image","highlight","note","ink","widget"].contains(&e["kind"].as_str().unwrap_or("")){return Err("Unsupported edit".into())}
 if e.get("path").is_some()||e.get("input").is_some()||e.get("output").is_some(){return Err("Remote file paths are not accepted. Insert or replace images on the host.".into())}
 if e["kind"]=="text"&&!matches!(e["font"].as_str(),None|Some("__original__"|"Helvetica"|"Times-Roman"|"Courier"|"zh-Hans")){return Err("Unsupported font".into())}Ok(())
}
pub struct Client{pub connections:Connections,pub draft:Option<(Value,u64)>,pub compatible:bool,invite:Invitation,config:Arc<ClientConfig>,pub revision:Option<u64>,pub pending:Option<(String,Value,u64)>}
pub struct Snapshot{pub path:PathBuf,pub name:String,pub revision:u64}
impl Client{
 pub fn new(code:&str)->Result<Self,String>{let invite=Invitation::decode(code)?;let der=B64.decode(&invite.certificate).map_err(err)?;let mut roots=RootCertStore::empty();roots.add(CertificateDer::from(der)).map_err(err)?;let config=ClientConfig::builder().with_root_certificates(roots).with_no_client_auth();Ok(Self{connections:Connections::default(),draft:None,compatible:true,invite,config:Arc::new(config),revision:None,pending:None})}
 pub fn exchange(&mut self,edit:Option<(Value,u64)>,cache:&Path)->Result<Option<Snapshot>,String>{
  if self.connections.stopped(){return Err("Session ended".into())}
  if let Some((edit,base))=edit{validate_edit(&edit)?;match &self.pending{Some((_,old,_)) if old!=&edit=>return Err("Retry or discard the pending edit first".into()),Some(_)=>{},None=>self.pending=Some((uuid::Uuid::new_v4().to_string(),edit,base))}}
  let address:SocketAddr=self.invite.address.parse().map_err(err)?;let socket=TcpStream::connect_timeout(&address,Duration::from_secs(5)).map_err(err)?;socket.set_read_timeout(Some(Duration::from_secs(120))).map_err(err)?;socket.set_write_timeout(Some(Duration::from_secs(30))).map_err(err)?;
  let _connection=self.connections.attach(&socket)?;
  let conn=ClientConnection::new(self.config.clone(),ServerName::try_from("bpdf.local").map_err(err)?).map_err(err)?;let mut stream=StreamOwned::new(conn,DeadlineSocket::new(socket,Duration::from_secs(120)));
  stream.sock.phase(Duration::from_secs(10),Duration::from_secs(10));
  while stream.conn.is_handshaking(){stream.conn.complete_io(&mut stream.sock).map_err(|_|"TLS handshake failed")?;}
  stream.sock.phase(Duration::from_secs(120),Duration::from_secs(15));
  let query=if let Some((id,e,r))=&self.pending{json!({"op":"edit","edit":e,"revision":r,"operationId":id,"token":self.invite.token,"capabilities":["errors-v1","snapshot-sha256"]})}else{json!({"op":"sync","revision":self.revision,"token":self.invite.token,"capabilities":["errors-v1","snapshot-sha256"]})};send(&mut stream,&query)?;let result=receive(&mut stream).map_err(|e|format!("Snapshot header: {e}"))?;
  self.compatible=!result["capabilities"].as_array().is_some_and(|values|values.iter().any(|v|v=="errors-v1"));
  if result["ok"]!=true{return Err(self.rejected(&result))}
  if result["unchanged"]==true{return Ok(None)}
  let size=result["bytes"].as_u64().filter(|n|*n<=MAX_PDF).ok_or("Invalid snapshot size")?;let revision=result["revision"].as_u64().ok_or("Invalid revision")?;
  let expected=result["sha256"].as_str();
  let hashes=result["capabilities"].as_array().is_some_and(|values|values.iter().any(|v|v=="snapshot-sha256"));
  if hashes&&!expected.is_some_and(|value|value.len()==64&&value.bytes().all(|b|b.is_ascii_hexdigit())){return Err("Missing snapshot checksum; local document retained".into())}
  stream.sock.phase(Duration::from_secs(120),Duration::from_secs(15));
  let mut temp=tempfile::NamedTempFile::new_in(cache).map_err(err)?;
  receive_snapshot(&mut stream,&mut temp,size,expected)?;
  temp.as_file_mut().sync_all().map_err(err)?;
  let path=cache.join(format!("shared-{}.pdf",uuid::Uuid::new_v4()));temp.persist_noclobber(&path).map_err(err)?;
  // Revision advances only when the caller has validated and adopted the snapshot.
  Ok(Some(Snapshot{path,name:result["name"].as_str().unwrap_or("Shared.pdf").chars().filter(|c|!c.is_control()&&*c!='/'&&*c!='\\').take(200).collect(),revision}))
 }
 fn rejected(&mut self,result:&Value)->String{
  let message=result["error"].as_str().unwrap_or("Collaboration request failed");
  let permanent=result["retryable"]==false||message.starts_with("COLLAB_CONFLICT:")||matches!(message,"Invitation expired or unauthorized"|"Session ended"|"Operation ID reused with different content");
  if permanent{if let Some((_,edit,base))=self.pending.take(){self.draft=Some((edit,base));}}
  message.chars().take(512).collect()
 }
 pub fn accepted(&mut self,revision:u64){self.revision=Some(revision);self.pending=None;}
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn transient_and_legacy_errors_preserve_operation_identity(){
  let certificate=rcgen::generate_simple_self_signed(vec!["bpdf.local".into()]).unwrap();
  let invite=Invitation{version:1,address:"127.0.0.1:1".into(),token:"a".repeat(64),certificate:B64.encode(certificate.cert.der())};
  let mut client=Client::new(&invite.encode().unwrap()).unwrap();
  let pending=(uuid::Uuid::new_v4().to_string(),json!({"kind":"note","text":"draft"}),4);client.pending=Some(pending.clone());
  client.rejected(&public_error("Collaboration is busy; retry shortly"));assert_eq!(client.pending,Some(pending.clone()));
  client.rejected(&json!({"ok":false,"error":"Unknown legacy failure"}));assert_eq!(client.pending,Some(pending.clone()));
  client.rejected(&public_error("COLLAB_CONFLICT: changed"));assert!(client.pending.is_none());assert_eq!(client.draft,Some((pending.1,4)));
 }
 #[test]fn network_errors_do_not_expose_worker_messages(){
  let result=public_error("Failed opening /Users/private/password.txt: SECRET_DOCUMENT_CONTENT");
  assert!(!result.to_string().contains("private"));assert!(!result.to_string().contains("SECRET"));assert_eq!(result["errorCode"],"PROCESSING_FAILED");
 }
 #[test]fn snapshot_checksum_rejects_corruption_and_legacy_streams_remain_compatible(){
  let bytes=b"shared document";let hash=format!("{:x}",Sha256::digest(bytes));let mut output=Vec::new();
  receive_snapshot(&mut &bytes[..],&mut output,bytes.len()as u64,Some(&hash)).unwrap();assert_eq!(output,bytes);
  assert!(receive_snapshot(&mut &bytes[..],&mut Vec::new(),bytes.len()as u64,Some(&"0".repeat(64))).is_err());
  assert!(receive_snapshot(&mut &bytes[..],&mut Vec::new(),bytes.len()as u64+1,None).is_err());
  receive_snapshot(&mut &bytes[..],&mut Vec::new(),bytes.len()as u64,None).unwrap();
 }
 #[test]fn authentication_rejects_wrong_lengths_and_content(){
  let token="a".repeat(64);assert!(authorized(Some(&token),&token));assert!(!authorized(None,&token));assert!(!authorized(Some("a"),&token));assert!(!authorized(Some(&"b".repeat(64)),&token));
 }
 #[test]fn expired_deadline_rejects_io_without_waiting_for_peer(){
  let listener=TcpListener::bind("127.0.0.1:0").unwrap();let socket=TcpStream::connect(listener.local_addr().unwrap()).unwrap();let (_peer,_)=listener.accept().unwrap();
  let mut socket=DeadlineSocket::new(socket,Duration::ZERO);let now=Instant::now();assert_eq!(socket.read(&mut[0;1]).unwrap_err().kind(),std::io::ErrorKind::TimedOut);assert!(now.elapsed()<Duration::from_secs(1));
  socket.write_until=Instant::now();assert_eq!(socket.write(b"x").unwrap_err().kind(),std::io::ErrorKind::TimedOut);
  socket.phase(Duration::from_secs(15),Duration::from_secs(120));
  assert!(socket.write_until>socket.read_until);assert_eq!(socket.write(b"x").unwrap(),1);
 }
 #[test]fn framing_is_bounded(){let mut b=&(MAX_FRAME as u32+1).to_be_bytes()[..];assert!(receive(&mut b).is_err());let mut buf=vec![];send(&mut buf,&json!({"ok":true})).unwrap();assert_eq!(receive(&mut &buf[..]).unwrap()["ok"],true);}
 #[test]fn local_only_and_paths_rejected(){assert!(local_address("192.168.1.2".parse().unwrap()));assert!(!local_address("8.8.8.8".parse().unwrap()));assert!(validate_edit(&json!({"kind":"image","path":"/private/file"})).is_err());}
}

#[cfg(test)]mod integration {
 use super::*;
 #[test]
 #[ignore = "requires bundled native runtime"]
 fn lan_roundtrip_conflicts_retry_auth_and_shutdown(){
  let engine=Engine::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources"));let temp=tempfile::tempdir().unwrap();let source=temp.path().join("fixture.pdf");engine.request(json!({"action":"fixture","output":source,"pages":2}),&crate::engine::fresh_cancel()).unwrap();let session=Arc::new(Mutex::new(Session::open(&engine,temp.path(),&source,String::new()).unwrap()));
  let host=Host::start(session.clone(),engine.clone(),"127.0.0.1:0".parse().unwrap()).unwrap();let mut a=Client::new(&host.invitation).unwrap();let mut b=Client::new(&host.invitation).unwrap();
  for client in [&mut a,&mut b]{let snap=client.exchange(None,temp.path()).unwrap().unwrap();assert_eq!(engine.info(&snap.path,"").unwrap()["pages"],2);client.accepted(snap.revision);std::fs::remove_file(snap.path).unwrap();}
  assert!(a.exchange(None,temp.path()).unwrap().is_none());
  // A slow unchanged-response writer must not hold the document lock.
  struct Probe{input:std::io::Cursor<Vec<u8>>,session:Arc<Mutex<Session>>}
  impl ProtocolStream for Probe{fn transfer(&mut self){}}
  impl Read for Probe{fn read(&mut self,b:&mut[u8])->std::io::Result<usize>{self.input.read(b)}}
  impl Write for Probe{fn write(&mut self,b:&[u8])->std::io::Result<usize>{assert!(self.session.try_lock().is_some());Ok(b.len())}fn flush(&mut self)->std::io::Result<()>{Ok(())}}
  let token=Invitation::decode(&host.invitation).unwrap().token;let mut bytes=Vec::new();send(&mut bytes,&json!({"token":token,"op":"sync","revision":0})).unwrap();
  let room=Room{session:session.clone(),engine:engine.clone(),token,stop:Arc::new(AtomicBool::new(false)),seen:Mutex::new(VecDeque::new()),hash:Mutex::new(None)};
  serve(&room,&mut Probe{input:std::io::Cursor::new(bytes),session:session.clone()}).unwrap();
  let edit=json!({"kind":"text","insert":true,"page":0,"rect":[50,200,500,250],"size":16,"text":"Shared edit","font":"Helvetica"});
  let first=a.exchange(Some((edit.clone(),0)),temp.path()).unwrap().unwrap();assert_eq!(first.revision,1);
  // The same ID must never acknowledge a different edit as successful.
  let original_pending=a.pending.clone();a.pending.as_mut().unwrap().1["text"]=json!("Tampered retry");
  assert!(a.exchange(None,temp.path()).err().unwrap().contains("different content"));assert_eq!(session.lock().view.revision,1);a.pending=original_pending;
  // Simulate a lost acknowledgement: replay must not apply twice.
  let replay=a.exchange(None,temp.path()).unwrap().unwrap();assert_eq!(replay.revision,1);a.accepted(1);
  assert!(b.exchange(Some((edit,0)),temp.path()).err().unwrap().starts_with("COLLAB_CONFLICT"));
  let changed=b.exchange(None,temp.path()).unwrap().unwrap();assert_eq!(changed.revision,1);let content=engine.request(json!({"action":"page","input":changed.path,"page":0}),&crate::engine::fresh_cancel()).unwrap();assert!(content["lines"].as_array().unwrap().iter().any(|l|l["text"]=="Shared edit"));b.accepted(1);
  // Different pages can commit from the same base without discarding either edit.
  let other=json!({"kind":"text","insert":true,"page":1,"rect":[50,200,500,250],"size":16,"text":"Parallel page edit","font":"Helvetica"});
  let parallel=b.exchange(Some((other,0)),temp.path()).unwrap().unwrap();assert_eq!(parallel.revision,2);b.accepted(2);
  let first_page=engine.request(json!({"action":"page","input":parallel.path,"page":0}),&crate::engine::fresh_cancel()).unwrap();assert!(first_page["lines"].as_array().unwrap().iter().any(|l|l["text"]=="Shared edit"));
  assert!(session.lock().can_apply(&json!({"kind":"text","page":0}),1));assert!(!session.lock().can_apply(&json!({"kind":"widget","page":0}),1));
  let mut invitation=Invitation::decode(&host.invitation).unwrap();invitation.token="0".repeat(64);let mut invalid=Client::new(&invitation.encode().unwrap()).unwrap();assert!(invalid.exchange(None,temp.path()).is_err());
  let unrelated=rcgen::generate_simple_self_signed(vec!["bpdf.local".into()]).unwrap();invitation.certificate=B64.encode(unrelated.cert.der());let mut wrong_cert=Client::new(&invitation.encode().unwrap()).unwrap();assert!(wrong_cert.exchange(None,temp.path()).is_err());
  drop(host);thread::sleep(Duration::from_millis(100));assert!(a.exchange(None,temp.path()).is_err());assert_eq!(session.lock().view.revision,2);
 }
}

// Wire errors must not disclose filesystem paths, engine stderr or document contents.
fn public_error(error:&str)->Value{
 let(code,message,retryable)=if error.starts_with("COLLAB_CONFLICT:"){("CONFLICT","COLLAB_CONFLICT: document changed; refresh before applying your edit",false)}
 else if error=="Collaboration is busy; retry shortly"{("BUSY",error,true)}
 else if error=="Invitation expired or unauthorized"{("UNAUTHORIZED",error,false)}
 else if error=="Session ended"||error=="CANCELLED"{("CLOSED","Session ended",false)}
 else if error=="Operation ID reused with different content"{("INVALID_OPERATION",error,false)}
 else if error.contains("TEXT_OVERFLOW"){("TEXT_OVERFLOW","TEXT_OVERFLOW: adjust the text area or font size",false)}
 else if error.contains("FONT_SYNC"){("FONT_SYNC","FONT_SYNC: choose a replacement font",false)}
 else{("PROCESSING_FAILED","Document operation failed; local changes retained",false)};
 json!({"ok":false,"error":message,"errorCode":code,"retryable":retryable,"capabilities":["errors-v1","snapshot-sha256"]})
}

fn receive_snapshot(reader:&mut impl Read,writer:&mut impl Write,size:u64,expected:Option<&str>)->Result<(),String>{
 let mut remaining=size;let mut hash=Sha256::new();let mut buffer=[0;64*1024];
 while remaining>0{let capacity=remaining.min(buffer.len()as u64)as usize;let count=reader.read(&mut buffer[..capacity]).map_err(|_|"Snapshot transfer interrupted; local document retained")?;if count==0{return Err("Incomplete transfer; local document retained".into())}writer.write_all(&buffer[..count]).map_err(|_|"Could not store snapshot; local document retained")?;hash.update(&buffer[..count]);remaining-=count as u64;}
 if let Some(expected)=expected{let actual=format!("{:x}",hash.finalize());if !bool::from(actual.as_bytes().ct_eq(expected.to_ascii_lowercase().as_bytes())){return Err("Snapshot checksum mismatch; local document retained".into())}}
 Ok(())
}
