//! Desktop session adapter for the shared iOS, macOS and Windows wire protocol.
use crate::{documents::Session,engine::Engine};
mod wire {
 include!("lan_wire.rs");
 #[cfg(test)]
 mod integration {
 use super::super::{DesktopDocument,Engine,Session};
 use super::*;
 #[test]
 #[ignore = "requires bundled native runtime"]
 fn lan_roundtrip_conflicts_retry_auth_and_shutdown(){
  let engine=Engine::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources"));let temp=tempfile::tempdir().unwrap();let source=temp.path().join("fixture.pdf");engine.request(json!({"action":"fixture","output":source,"pages":2}),&crate::engine::fresh_cancel()).unwrap();let session=Arc::new(Mutex::new(Session::open(&engine,temp.path(),&source,String::new()).unwrap()));
  let recovery=temp.path().join("recoveries");
  session.lock().recovery=Some(recovery.clone());
  let host=Host::start(session.clone(),engine.clone(),"127.0.0.1:0".parse().unwrap()).unwrap();let mut a=Client::new(&host.invitation).unwrap();let mut b=Client::new(&host.invitation).unwrap();
  for client in [&mut a,&mut b]{let snap=client.exchange(None,temp.path()).unwrap().unwrap();assert_eq!(engine.info(&snap.path,"").unwrap()["pages"],2);client.accepted(snap.revision);std::fs::remove_file(snap.path).unwrap();}
  assert!(a.exchange(None,temp.path()).unwrap().is_none());
  // A slow unchanged-response writer must not hold the document lock.
  struct Probe{input:std::io::Cursor<Vec<u8>>,session:Arc<Mutex<Session>>}
  impl ProtocolStream for Probe{fn transfer(&mut self){}}
  impl Read for Probe{fn read(&mut self,b:&mut[u8])->std::io::Result<usize>{self.input.read(b)}}
  impl Write for Probe{fn write(&mut self,b:&[u8])->std::io::Result<usize>{assert!(self.session.try_lock().is_some());Ok(b.len())}fn flush(&mut self)->std::io::Result<()>{Ok(())}}
  let token=Invitation::decode(&host.invitation).unwrap().token;let mut bytes=Vec::new();send(&mut bytes,&json!({"token":token,"op":"sync","revision":0})).unwrap();
  let room=Room{document:Arc::new(DesktopDocument{session:session.clone(),engine:engine.clone()}),token,stop:Arc::new(AtomicBool::new(false)),seen:Mutex::new(VecDeque::new()),hash:Mutex::new(None)};
  let mut probe=Probe{input:std::io::Cursor::new(bytes),session:session.clone()};let request=receive(&mut probe).unwrap();serve(&room,&mut probe,request).unwrap();
  let edit=json!({"kind":"text","insert":true,"page":0,"rect":[50,200,500,250],"size":16,"text":"Shared edit","font":"Helvetica"});
  let first=a.exchange(Some((edit.clone(),0)),temp.path()).unwrap().unwrap();assert_eq!(first.revision,1);
  // The same ID must never acknowledge a different edit as successful.
  // Simulate a broken idle transport immediately after the host has
  // committed. Retry the unacknowledged operation on a fresh connection.
  let live=a.link.as_ref().expect("connection reuse negotiated");
  let original_port=live.stream.sock.socket.local_addr().unwrap();
  live.stream.sock.socket.shutdown(std::net::Shutdown::Both).unwrap();
  let same_id=a.pending.as_ref().unwrap().0.clone();
  let recovered=a.exchange(None,temp.path()).unwrap().unwrap();
  assert_ne!(a.link.as_ref().unwrap().stream.sock.socket.local_addr().unwrap(),original_port);
  assert_eq!(a.pending.as_ref().unwrap().0,same_id);
  assert_eq!(recovered.revision,1);
  assert_eq!(session.lock().view.revision,1);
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
  let offline=json!({"kind":"note","text":"draft offline","page":0,"rect":[20,20,40,40]});
  assert!(a.exchange(Some((offline.clone(),2)),temp.path()).is_err());
  let queued=a.pending.clone().unwrap();
  assert_eq!(queued.1,offline);assert_eq!(queued.2,2);
  assert!(a.exchange(None,temp.path()).is_err());assert_eq!(a.pending.as_ref().unwrap(),&queued);
  let id=session.lock().view.id.clone();
  drop(session);
  let key=format!("{id}.pdf");
  let saved=crate::recovery::file(&recovery,&key).unwrap();
  assert_eq!(crate::recovery::list(&recovery).unwrap().len(),1);
  let page=engine.request(json!({"action":"page","input":saved,"page":1}),&crate::engine::fresh_cancel()).unwrap();
  assert!(page["lines"].as_array().unwrap().iter().any(|l|l["text"]=="Parallel page edit"));
 }
}


}
pub use wire::{Host,Client,local_address};
use wire::{SharedDocument,SharedFile};
use parking_lot::Mutex;
use serde_json::Value;
use std::{net::SocketAddr,sync::{Arc,atomic::AtomicBool},time::Duration};

struct DesktopDocument { session:Arc<Mutex<Session>>, engine:Engine }
impl SharedDocument for DesktopDocument {
 fn apply(&self,edit:Value,base:u64,stop:&Arc<AtomicBool>)->Result<(),String>{
  crate::documents::apply_edit(&self.session,&self.engine,edit,Some(base),stop).map(|_|())
 }
 fn capture(&self,known:Option<u64>)->Result<Option<SharedFile>,String>{
  let session=self.session.try_lock_for(Duration::from_secs(2)).ok_or("Collaboration is busy; retry shortly")?;
  let revision=session.view.revision;
  if known==Some(revision){return Ok(None)}
  let snapshot=session.snapshot(None)?;
  Ok(Some(SharedFile{path:snapshot.path.clone(),name:snapshot.view.name.clone(),revision,lease:Box::new(snapshot)}))
 }
}
impl Host{
 pub fn start(session:Arc<Mutex<Session>>,engine:Engine,bind:SocketAddr)->Result<Self,String>{
  Self::listen(Arc::new(DesktopDocument{session,engine}),bind)
 }
}

#[cfg(all(test,target_os="macos"))]
#[test]
#[ignore = "run via scripts/ios-simulator.py --verify"]
fn iphone_interop() {
    use std::{fs, path::PathBuf, thread, time::Instant};
    let Some(folder) = std::env::var_os("BPDF_SIMULATOR_PROBE") else { return };
    let folder = PathBuf::from(folder);
    let engine = Engine::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources"));
    let temp = tempfile::tempdir().unwrap();
    let session = Arc::new(Mutex::new(Session::open(
        &engine, temp.path(), &folder.join("sample.pdf"), String::new()
    ).unwrap()));
    let host = Host::start(session.clone(), engine.clone(), "127.0.0.1:0".parse().unwrap()).unwrap();
    fs::write(folder.join("code.tmp"), &host.invitation).unwrap();
    fs::rename(folder.join("code.tmp"), folder.join("desktop")).unwrap();
    let start = Instant::now();
    while !folder.join("mobile").exists(){
        assert!(start.elapsed() < Duration::from_secs(90) && !folder.join("failed").exists());
        thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(session.lock().view.revision, 1);
    let mut guest = Client::new(&fs::read_to_string(folder.join("mobile")).unwrap()).unwrap();
    let first = guest.exchange(None,temp.path()).unwrap().unwrap();
    assert_eq!(engine.info(&first.path,"").unwrap()["pages"],3);
    guest.accepted(first.revision);
    let note = serde_json::json!({"kind":"note","text":"Guest on Mac","page":0,"rect":[80,70,98,88]});
    let result = guest.exchange(Some((note,first.revision)),temp.path()).unwrap().unwrap();
    assert_eq!(result.revision,1);
    assert_eq!(engine.info(&result.path,"").unwrap()["pages"],3);
    guest.accepted(result.revision);
    assert!(guest.exchange(None,temp.path()).unwrap().is_none());
    fs::write(folder.join("confirmed"),b"ok").unwrap();
}
