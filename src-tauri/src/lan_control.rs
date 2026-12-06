//! Bounded LAN admission and interruptible sockets, independent of document/client locks.
use parking_lot::Mutex;
use std::{collections::HashMap, net::{IpAddr, Shutdown, TcpStream}, sync::{Arc, atomic::{AtomicBool, AtomicU64, Ordering}}, time::{Duration, Instant}};

#[derive(Clone, Default)]
pub struct Connections(Arc<Inner>);
#[derive(Default)]
struct Inner { stop:AtomicBool, next:AtomicU64, sockets:Mutex<HashMap<u64,TcpStream>> }
pub struct SocketLease { owner:Connections, id:u64 }
impl Connections {
 pub fn attach(&self,socket:&TcpStream)->Result<SocketLease,String>{
  let mut sockets=self.0.sockets.lock();
  if self.0.stop.load(Ordering::Acquire){return Err("Session ended".into())}
  if sockets.len()>=8{return Err("Collaboration is busy; retry shortly".into())}
  let id=self.0.next.fetch_add(1,Ordering::Relaxed);
  sockets.insert(id,socket.try_clone().map_err(|_|"Could not track connection")?);
  Ok(SocketLease{owner:self.clone(),id})
 }
 pub fn close(&self){
  self.0.stop.store(true,Ordering::Release);
  for socket in self.0.sockets.lock().values(){let _=socket.shutdown(Shutdown::Both);}
 }
 pub fn stopped(&self)->bool{self.0.stop.load(Ordering::Acquire)}
}
impl Drop for SocketLease{fn drop(&mut self){self.owner.0.sockets.lock().remove(&self.id);}}

struct Peer { tokens:f64, at:Instant, failures:u32, window:Instant, blocked:Option<Instant> }
#[derive(Default)]
pub struct Admission { peers:HashMap<IpAddr,Peer> }
impl Admission {
 pub fn accept(&mut self,ip:IpAddr,now:Instant)->bool{
  self.peers.retain(|_,peer|now.saturating_duration_since(peer.at)<Duration::from_secs(300));
  if !self.peers.contains_key(&ip)&&self.peers.len()>=1024{return false}
  let peer=self.peers.entry(ip).or_insert(Peer{tokens:16.,at:now,failures:0,window:now,blocked:None});
  peer.tokens=(peer.tokens+now.saturating_duration_since(peer.at).as_secs_f64()*4.).min(16.);peer.at=now;
  if peer.blocked.is_some_and(|until|now<until)||peer.tokens<1.{return false}
  peer.tokens-=1.;true
 }
 pub fn failed_auth(&mut self,ip:IpAddr,now:Instant){
  if let Some(peer)=self.peers.get_mut(&ip){
   if now.saturating_duration_since(peer.window)>=Duration::from_secs(60){peer.window=now;peer.failures=0;}
   peer.failures+=1;if peer.failures>=10{peer.blocked=Some(now+Duration::from_secs(30));peer.failures=0;}
  }
 }
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn flood_is_bounded_without_blocking_other_peers(){
  let mut gate=Admission::default();let now=Instant::now();let a="127.0.0.1".parse().unwrap();let b="127.0.0.2".parse().unwrap();
  for _ in 0..16{assert!(gate.accept(a,now));}assert!(!gate.accept(a,now));assert!(gate.accept(b,now));
  assert!(gate.accept(a,now+Duration::from_secs(1)));for _ in 0..10{gate.failed_auth(a,now);}
  assert!(!gate.accept(a,now+Duration::from_secs(1)));assert!(gate.accept(a,now+Duration::from_secs(31)));
 }
 #[test]fn closing_connections_interrupts_reads_and_prevents_reuse(){
  use std::io::Read;let listener=std::net::TcpListener::bind("127.0.0.1:0").unwrap();
  let mut client=TcpStream::connect(listener.local_addr().unwrap()).unwrap();let (server,_)=listener.accept().unwrap();
  let control=Connections::default();let _lease=control.attach(&server).unwrap();control.close();
  client.set_read_timeout(Some(Duration::from_millis(100))).unwrap();assert!(matches!(client.read(&mut[0]),Ok(0)|Err(_)));
  assert!(control.attach(&server).is_err());
 }
}
