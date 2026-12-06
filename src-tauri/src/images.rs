//! WebViews receive opaque, bounded image grants, never access to the PDF cache.
use parking_lot::Mutex;
use std::{collections::VecDeque,fs::File,io::Read,path::{Path,PathBuf},sync::Arc};
const MAX_IMAGE:u64=128*1024*1024;
struct Image { token:String,owner:String,path:PathBuf,file:Arc<Mutex<File>> }
#[derive(Default)]pub struct Images(Mutex<VecDeque<Image>>);
fn png_header(file:&mut File)->Result<(),String>{
 let mut header=[0u8;24];file.read_exact(&mut header).map_err(|_|"Incomplete preview")?;
 if &header[..8]!=b"\x89PNG\r\n\x1a\n"||&header[12..16]!=b"IHDR"{return Err("Invalid preview format".into())}
 let width=u32::from_be_bytes(header[16..20].try_into().unwrap())as u64;let height=u32::from_be_bytes(header[20..24].try_into().unwrap())as u64;
 if width==0||height==0||width*height>40_000_000{return Err("Preview exceeds pixel limit".into())}Ok(())
}
impl Images{
 pub fn register(&self,cache:&Path,path:&Path,owner:&str)->Result<String,String>{
  let path=path.canonicalize().map_err(|_|"Preview is no longer available")?;
  if !path.starts_with(cache.canonicalize().map_err(|_|"Missing preview cache")?){return Err("Preview outside application cache".into())}
  let mut file=File::open(&path).map_err(|_|"Preview is unavailable")?;
  if file.metadata().map_err(|_|"Preview is unavailable")?.len()>MAX_IMAGE{return Err("Preview exceeds size limit".into())}png_header(&mut file)?;
  let mut entries=self.0.lock();
  if let Some(index)=entries.iter().position(|entry|entry.path==path&&entry.owner==owner){let entry=entries.remove(index).unwrap();let token=entry.token.clone();entries.push_back(entry);return Ok(token)}
  let token=uuid::Uuid::new_v4().to_string();entries.push_back(Image{token:token.clone(),owner:owner.into(),path,file:Arc::new(Mutex::new(file))});
  while entries.len()>256{entries.pop_front();}Ok(token)
 }
 pub fn read(&self,token:&str)->Result<Vec<u8>,String>{
  uuid::Uuid::parse_str(token).map_err(|_|"Invalid preview token")?;
  let file=self.0.lock().iter().find(|entry|entry.token==token).map(|entry|entry.file.clone()).ok_or("Preview expired")?;
  // Keep the granted file open: replacing its former path cannot redirect this token.
  let mut file=file.lock();
  use std::io::{Seek,SeekFrom};file.seek(SeekFrom::Start(0)).map_err(|_|"Preview expired")?;png_header(&mut file)?;
  file.seek(SeekFrom::Start(0)).map_err(|_|"Preview expired")?;
  let mut bytes=Vec::new();(&mut *file).take(MAX_IMAGE+1).read_to_end(&mut bytes).map_err(|_|"Preview unavailable")?;
  if bytes.len()as u64>MAX_IMAGE{return Err("Preview exceeds size limit".into())}Ok(bytes)
 }
 pub fn close(&self,owner:&str){self.0.lock().retain(|entry|entry.owner!=owner);}
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn cache_documents_and_unregistered_files_are_not_exposed(){
  let temp=tempfile::tempdir().unwrap();let store=Images::default();let pdf=temp.path().join("secret.pdf");std::fs::write(&pdf,b"%PDF private content").unwrap();assert!(store.register(temp.path(),&pdf,"doc").is_err());
  let mut png=b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();png.extend(1u32.to_be_bytes());png.extend(1u32.to_be_bytes());let image=temp.path().join("page.png");std::fs::write(&image,&png).unwrap();
  let token=store.register(temp.path(),&image,"doc").unwrap();assert_eq!(store.read(&token).unwrap(),png);
  assert!(store.read("../secret.pdf").is_err());assert!(store.read(&uuid::Uuid::new_v4().to_string()).is_err());
  std::fs::rename(&image,temp.path().join("previous.png")).unwrap();
  std::fs::write(&image,b"replacement private file").unwrap();
  assert_eq!(store.read(&token).unwrap(),png);
  store.close("doc");assert!(store.read(&token).is_err());
 }
}
