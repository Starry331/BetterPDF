use crate::engine::{Engine,fresh_cancel};
use serde::Serialize;
use serde_json::{Value,json};
use std::{fs,path::{Path,PathBuf}};
use uuid::Uuid;
use std::sync::Arc;
use parking_lot::Mutex;

/// A hard-linked immutable version survives history pruning and document close.
/// It lives beside the session directory; no full-document copy on APFS/NTFS.
pub struct Snapshot {
 pub path:PathBuf, pub password:String, pub view:SessionView,
 pub cache:PathBuf, pub office:Option<PathBuf>, _lease:tempfile::TempDir,
}
fn render_key(dir:&Path,view:&SessionView,page:usize,scale:f64)->Result<(PathBuf,f64),String>{
 if page>=view.pages||!scale.is_finite()||!(0.1..=4.0).contains(&scale){return Err("Invalid page or zoom".into())}
 let scale=(scale*20.).round()/20.;
 Ok((dir.join(format!("render-{}-{page}-{}.png",view.revision,(scale*100.)as u32)),scale))
}
impl Snapshot {
 pub fn preview_edit(&self,engine:&Engine,mut edit:Value,cancel:&crate::engine::Cancel)->Result<String,String>{
  if self.view.format!="pdf"{return Err("Preview requires a PDF document".into())}
  let page=edit["page"].as_u64().ok_or("Missing page")?;
  if page>=self.view.pages as u64{return Err("Page out of range".into())}
  let temp=tempfile::tempdir_in(self._lease.path()).map_err(|e|e.to_string())?;
  let source=temp.path().join("source.pdf");let edited=temp.path().join("edited.pdf");
  engine.request(json!({"action":"extract","input":self.path,"password":self.password,"output":source,"options":{"pages":(page+1).to_string()}}),cancel)?;
  edit["page"]=json!(0);
  engine.request(json!({"action":"edit","input":source,"output":edited,"edit":edit}),cancel)?;
  let image=temp.path().join("preview.png");
  engine.request(json!({"action":"render","input":edited,"page":0,"scale":0.65,"output":image}),cancel)?;
  crate::engine::cancelled(cancel)?;let target=self.cache.join(format!("edit-preview-{}.png",Uuid::new_v4()));fs::rename(image,&target).map_err(|e|e.to_string())?;
  Ok(target.to_string_lossy().into())
 }

 pub fn render(&self,engine:&Engine,page:usize,scale:f64,cancel:&crate::engine::Cancel)->Result<PathBuf,String>{
  crate::engine::cancelled(cancel)?;
  let (path,scale)=render_key(&self.cache,&self.view,page,scale)?;
  if !path.exists(){
   let temp=tempfile::Builder::new().suffix(".png").tempfile_in(&self.cache).map_err(|e|e.to_string())?;
   engine.request(json!({"action":"render","input":self.path,"password":self.password,"page":page,"scale":scale,"output":temp.path()}),cancel)?;
   crate::engine::cancelled(cancel)?;
   use std::io::Read;let mut signature=[0;8];fs::File::open(temp.path()).and_then(|mut f|f.read_exact(&mut signature)).map_err(|_|"Incomplete rendered image")?;
   if signature!=*b"\x89PNG\r\n\x1a\n"{return Err("Invalid rendered image".into())}
   match temp.persist_noclobber(&path){Ok(_)=>{},Err(e) if e.error.kind()==std::io::ErrorKind::AlreadyExists=>{},Err(e)=>return Err(e.to_string())}
   trim_render_cache(&self.cache,&path);
  }Ok(path)
 }
}
#[derive(Clone,Serialize)]
#[serde(rename_all="camelCase")]
pub struct SessionView{pub format:String,pub id:String,pub path:String,pub name:String,pub pages:usize,pub bounds:Value,pub outline:Value,pub revision:u64,pub dirty:bool,pub can_undo:bool,pub can_redo:bool}
pub struct Session{
 pub recovery:Option<PathBuf>,
 responses:bpdf_core::cache::Recent<String,Arc<Vec<u8>>>,
pub edit_lock:Arc<Mutex<()>>,pub original_stamp:Option<(u64,std::time::SystemTime)>,pub view:SessionView,pub dir:PathBuf,pub versions:Vec<PathBuf>,pub cursor:usize,pub password:String,pub saved_cursor:usize,pub page_revisions:std::collections::HashMap<usize,u64>,pub revision_floor:u64}
fn file_stamp(path:&Path)->Option<(u64,std::time::SystemTime)>{let m=fs::metadata(path).ok()?;Some((m.len(),m.modified().ok()?))}
pub fn create_private_session_dir(path:&Path)->std::io::Result<()>{
 let mut builder=fs::DirBuilder::new();builder.recursive(true);
 #[cfg(unix)] {use std::os::unix::fs::DirBuilderExt;builder.mode(0o700);}
 builder.create(path)
}
impl Session{
 pub fn forget(&self)->Result<(),String>{
  if let Some(root)=&self.recovery {crate::recovery::remove(root,&format!("{}.{}",self.view.id,self.view.format))?;}
  Ok(())
 }
 fn checkpoint(&self,source:&Path)->Result<(),String>{
  if let Some(root)=&self.recovery {
   crate::recovery::put(root,&format!("{}.{}",self.view.id,self.view.format),source)?;
  }
  Ok(())
 }
 pub fn cached_render(&self,revision:Option<u64>,page:usize,scale:f64)->Result<Option<PathBuf>,String>{
  if revision.is_some_and(|r|r!=self.view.revision){return Err("STALE_REVISION: document changed".into())}
  let (path,_)=render_key(&self.dir,&self.view,page,scale)?;
  Ok(fs::symlink_metadata(&path).is_ok_and(|m|crate::recovery::plain(&m)).then_some(path))
 }
 pub fn cache_bytes(&mut self,clear:bool)->Result<u64,String>{
  if clear {self.responses.clear();}
  let mut total=self.responses.bytes() as u64;
  for item in fs::read_dir(&self.dir).map_err(|_|"Cannot inspect preview cache")? {
   let entry=item.map_err(|_|"Cannot inspect preview cache")?;
   let name=entry.file_name();let name=name.to_string_lossy();
   if !name.starts_with("render-")||!name.ends_with(".png"){continue}
   let Ok(meta)=fs::symlink_metadata(entry.path()) else {continue};
   if !crate::recovery::plain(&meta){continue}
   if clear && fs::remove_file(entry.path()).is_ok(){continue}
   total+=meta.len();
  }
  Ok(total)
 }
 pub fn cached(&mut self,revision:Option<u64>,key:&String)->Option<Arc<Vec<u8>>>{
  if revision.is_some_and(|r|r!=self.view.revision){return None}
  self.responses.get(key)
 }
 pub fn remember(&mut self,rev:u64,key:String,bytes:Vec<u8>){
  if rev==self.view.revision{let size=bytes.len()+key.len();self.responses.put(key,Arc::new(bytes),size);}
 }

 pub fn snapshot(&self,revision:Option<u64>)->Result<Snapshot,String>{
  if revision.is_some_and(|r|r!=self.view.revision){return Err("STALE_REVISION: document changed".into())}
  let lease=tempfile::Builder::new().prefix("lease-").tempdir_in(self.dir.parent().ok_or("Missing cache directory")?).map_err(|e|e.to_string())?;
  let path=lease.path().join("document.pdf");
  if fs::hard_link(self.current(),&path).is_err(){fs::copy(self.current(),&path).map_err(|e|e.to_string())?;}
  let office=if self.view.format!="pdf"{let target=lease.path().join("document").with_extension(&self.view.format);let source=self.office_source();if fs::hard_link(&source,&target).is_err(){fs::copy(source,&target).map_err(|e|e.to_string())?;}Some(target)}else{None};
  Ok(Snapshot{office,path,password:self.password.clone(),view:self.view.clone(),cache:self.dir.clone(),_lease:lease})
 }
 pub fn open(engine:&Engine,cache:&Path,path:&Path,password:String)->Result<Self,String>{
  if crate::office::supported(path){
   let original=path.canonicalize().map_err(|e|e.to_string())?;
   let temp=tempfile::tempdir_in(cache).map_err(|e|e.to_string())?;
   let ext=crate::office::format(&original);let modern=match ext.as_str(){"doc"=>"docx","xls"=>"xlsx","ppt"=>"pptx",_=>ext.as_str()};
   let source=temp.path().join("source").with_extension(modern);
   if ext==modern{fs::copy(&original,&source).map_err(|e|e.to_string())?;}else{crate::jobs::office_convert(engine,&original,&source,temp.path(),modern,&fresh_cancel())?;}
   engine.worker(json!({"mode":"office_page","input":source}),&[&source],&[],&fresh_cancel())?;
   let preview=temp.path().join("preview.pdf");crate::jobs::office_convert(engine,&source,&preview,temp.path(),"pdf",&fresh_cancel())?;
   let mut session=Self::open(engine,cache,&preview,String::new())?;
   fs::copy(&source,session.current().with_extension(modern)).map_err(|e|e.to_string())?;
   session.original_stamp=file_stamp(&original);session.view.format=modern.into();session.view.path=original.to_string_lossy().into();session.view.name=original.file_name().unwrap_or_default().to_string_lossy().into();return Ok(session)
  }
  let path=path.canonicalize().map_err(|e|e.to_string())?;if !path.is_file(){return Err("Not a file".into())}let info=engine.info(&path,&password)?;
  let id=Uuid::new_v4().to_string();let dir=cache.join(&id);create_private_session_dir(&dir).map_err(|e|e.to_string())?;
  let snapshot=dir.join("original.pdf");fs::copy(&path,&snapshot).map_err(|e|e.to_string())?;
  let view=SessionView{format:"pdf".into(),id,path:path.to_string_lossy().into(),name:path.file_name().unwrap_or_default().to_string_lossy().into(),pages:info["pages"].as_u64().unwrap_or(0) as usize,bounds:info["bounds"].clone(),outline:info["outline"].clone(),revision:0,dirty:false,can_undo:false,can_redo:false};
  Ok(Self{recovery:None,responses:bpdf_core::cache::Recent::new(8<<20,64),edit_lock:Default::default(),original_stamp:file_stamp(&path),view,dir,versions:vec![snapshot],cursor:0,password,saved_cursor:0,page_revisions:Default::default(),revision_floor:0})
 }
 pub fn current(&self)->&Path{&self.versions[self.cursor]}
 pub fn office_source(&self)->PathBuf{self.current().with_extension(&self.view.format)}
 pub fn office_page(&self,offset:usize,query:&str,part:&str)->Result<crate::office::Page,String>{if self.view.format=="pdf"{return Err("Not an Office document".into())}crate::office::page(&self.office_source(),offset,query,part)}
 pub fn office_edit(&mut self,engine:&Engine,id:usize,value:&str,kind:&str,style:&Value,revision:u64,cancel:&crate::engine::Cancel)->Result<SessionView,String>{
  let prepared=PreparedOffice::new(self.snapshot(Some(revision))?,engine,id,value,kind,style,cancel)?;
  prepared.commit(self,cancel)
 }
 pub fn can_apply(&self,edit:&Value,base:u64)->bool{if base>self.view.revision||base<self.revision_floor{return false}if base==self.view.revision{return true}if edit["kind"]=="widget"{return false}let Some(page)=edit["page"].as_u64() else{return false};page<(self.view.pages as u64)&&self.page_revisions.get(&(page as usize)).copied().unwrap_or(self.revision_floor)<=base}
 pub fn preview_edit(&self,engine:&Engine,edit:Value)->Result<String,String>{self.snapshot(None)?.preview_edit(engine,edit,&fresh_cancel())}
 pub fn edit(&mut self,engine:&Engine,edit:Value)->Result<SessionView,String>{
  if self.view.format!="pdf"{return Err("Use the Office content editor for this document".into())}
  let edited_page=edit["page"].as_u64().unwrap_or(0)as usize;let global=edit["kind"]=="widget";
  // Failed edits (including remote edits) must not accumulate partial PDFs.
  let staging=tempfile::tempdir_in(&self.dir).map_err(|e|e.to_string())?;
  let staged=staging.path().join("edited.pdf");
  let info=engine.request(json!({"action":"edit","input":self.current(),"password":self.password,"output":staged,"edit":edit}),&fresh_cancel())?;
  let path=self.dir.join(format!("edit-{}.pdf",Uuid::new_v4()));
  fs::rename(&staged,&path).map_err(|e|e.to_string())?;
  if self.saved_cursor>self.cursor{self.saved_cursor=usize::MAX;}for old in self.versions.drain(self.cursor+1..){let _=fs::remove_file(old);}self.versions.push(path);self.cursor+=1;
  self.view.bounds=info["bounds"].clone();self.trim_history();self.update();if global{self.revision_floor=self.view.revision;}else{self.page_revisions.insert(edited_page,self.view.revision);}Ok(self.view.clone())
 }
 fn trim_history(&mut self){let mut bytes:u64=self.versions.iter().filter_map(|p|fs::metadata(p).ok()).map(|m|m.len()).sum();if self.view.format!="pdf"{bytes+=self.versions.iter().filter_map(|p|fs::metadata(p.with_extension(&self.view.format)).ok()).map(|m|m.len()).sum::<u64>();}while self.versions.len()>2&&(self.versions.len()>32||bytes>512*1024*1024){let old=self.versions.remove(1);bytes=bytes.saturating_sub(fs::metadata(&old).map(|m|m.len()).unwrap_or(0));if self.view.format!="pdf"{bytes=bytes.saturating_sub(fs::metadata(old.with_extension(&self.view.format)).map(|m|m.len()).unwrap_or(0));let _=fs::remove_file(old.with_extension(&self.view.format));}let _=fs::remove_file(old);self.cursor-=1;if self.saved_cursor==1{self.saved_cursor=usize::MAX;}else if self.saved_cursor!=usize::MAX&&self.saved_cursor>1{self.saved_cursor-=1;}}}
 pub fn history(&mut self,direction:&str)->Result<SessionView,String>{let next=match direction{"undo" if self.cursor>0=>self.cursor-1,"redo" if self.cursor+1<self.versions.len()=>self.cursor+1,_=>return Err("No history in that direction".into())};
  if next==self.saved_cursor{self.forget()?}else{self.checkpoint(&self.versions[next].with_extension(&self.view.format))?}
  self.cursor=next;self.update();self.revision_floor=self.view.revision;Ok(self.view.clone())}
 fn update(&mut self){self.responses.clear();self.view.revision+=1;self.view.dirty=self.cursor!=self.saved_cursor;self.view.can_undo=self.cursor>0;self.view.can_redo=self.cursor+1<self.versions.len();for e in fs::read_dir(&self.dir).into_iter().flatten().flatten(){if e.file_name().to_string_lossy().starts_with("render-"){let _=fs::remove_file(e.path());}}}
 pub fn render(&self,engine:&Engine,page:usize,scale:f64)->Result<PathBuf,String>{self.snapshot(None)?.render(engine,page,scale,&fresh_cancel())}
 fn trim_cache(&self,keep:&Path){trim_render_cache(&self.dir,keep);}

 pub fn save_original(&mut self)->Result<(),String>{
  let output=PathBuf::from(&self.view.path);
  if crate::office::format(&output)!=self.view.format{return Err("Legacy document requires Save As in the compatible format.".into())}
  if self.original_stamp.is_none()||file_stamp(&output)!=self.original_stamp{return Err("Original file changed outside BPDF. Use Save As to preserve both versions.".into())}
  let temp=tempfile::NamedTempFile::new_in(output.parent().ok_or("Invalid output path")?).map_err(|e|e.to_string())?;
  fs::copy(if self.view.format=="pdf"{self.current().to_path_buf()}else{self.office_source()},temp.path()).map_err(|e|e.to_string())?;
  fs::set_permissions(temp.path(),fs::metadata(&output).map_err(|e|e.to_string())?.permissions()).map_err(|e|e.to_string())?;
  temp.as_file().sync_all().map_err(|e|e.to_string())?;
  if file_stamp(&output)!=self.original_stamp{return Err("Original file changed during save. Use Save As.".into())}
  temp.persist(&output).map_err(|e|e.to_string())?;
  crate::recovery::sync_directory(output.parent().ok_or("Invalid output path")?)?;
  self.original_stamp=file_stamp(&output);self.saved_cursor=self.cursor;self.view.dirty=false;self.forget()
 }
 pub fn save(&mut self,output:&Path)->Result<(),String>{if crate::office::format(output)!=self.view.format{return Err(format!("Save this document as .{}",self.view.format))}if output.exists(){return Err("Output already exists. Choose a new name to preserve the original.".into())}let parent=output.parent().ok_or("Invalid output path")?;let temp=tempfile::NamedTempFile::new_in(parent).map_err(|e|e.to_string())?;fs::copy(if self.view.format=="pdf"{self.current().to_path_buf()}else{self.office_source()},temp.path()).map_err(|e|e.to_string())?;temp.as_file().sync_all().map_err(|e|e.to_string())?;temp.persist_noclobber(output).map_err(|e|e.to_string())?;crate::recovery::sync_directory(parent)?;self.saved_cursor=self.cursor;self.view.dirty=false;self.forget()}
}
impl Drop for Session{fn drop(&mut self){let _=fs::remove_dir_all(&self.dir);}}

#[cfg(test)]
mod tests {
 use super::*;
 #[cfg(unix)]
 #[test]
 fn session_cache_is_private_to_its_owner(){
  use std::os::unix::fs::PermissionsExt;
  let temp=tempfile::tempdir().unwrap();let path=temp.path().join("session");create_private_session_dir(&path).unwrap();
  assert_eq!(fs::metadata(path).unwrap().permissions().mode()&0o777,0o700);
 }

 #[test]
 fn cache_eviction_preserves_requested_page_and_document() {
  let temp=tempfile::tempdir().unwrap();let dir=temp.path().join("session");fs::create_dir(&dir).unwrap();
  let original=dir.join("original.pdf");fs::write(&original,b"original").unwrap();
  let s=Session{recovery:None,responses:bpdf_core::cache::Recent::new(8<<20,64),edit_lock:Default::default(),original_stamp:None,view:SessionView{format:"pdf".into(),id:"test".into(),path:original.to_string_lossy().into(),name:"test.pdf".into(),pages:1,bounds:json!([]),outline:json!([]),revision:0,dirty:false,can_undo:false,can_redo:false},dir,versions:vec![original.clone()],cursor:0,password:String::new(),saved_cursor:0,page_revisions:Default::default(),revision_floor:0};
  let keep=s.dir.join("render-current.png");let old=s.dir.join("render-old.png");
  fs::File::create(&keep).unwrap().set_len(97*1024*1024).unwrap();
  fs::File::create(&old).unwrap().set_len(1024).unwrap();
  s.trim_cache(&keep);
  assert!(keep.exists());assert!(!old.exists());assert_eq!(fs::read(&original).unwrap(),b"original");
  assert!(s.snapshot(Some(1)).is_err());
  let snapshot=s.snapshot(Some(0)).unwrap();let leased_path=snapshot.path.clone();
  // A reader retains its exact bytes even if the owning tab is closed.
  drop(s);assert!(!original.exists());assert_eq!(fs::read(&leased_path).unwrap(),b"original");
  drop(snapshot);assert!(!leased_path.exists());
 }

 #[test]
 fn history_tracks_the_last_saved_version_and_never_overwrites() {
  let temp=tempfile::tempdir().unwrap();let dir=temp.path().join("session");fs::create_dir(&dir).unwrap();
  let original=dir.join("original.pdf");let edited=dir.join("edited.pdf");fs::write(&original,b"original").unwrap();fs::write(&edited,b"edited").unwrap();
  let mut s=Session{recovery:None,responses:bpdf_core::cache::Recent::new(8<<20,64),edit_lock:Default::default(),original_stamp:None,view:SessionView{format:"pdf".into(),id:"test".into(),path:original.to_string_lossy().into(),name:"test.pdf".into(),pages:1,bounds:json!([[0,0,100,100]]),outline:json!([]),revision:1,dirty:true,can_undo:true,can_redo:false},dir,versions:vec![original.clone(),edited],cursor:1,password:String::new(),saved_cursor:0,page_revisions:Default::default(),revision_floor:0};
  let output=temp.path().join("copy.pdf");s.save(&output).unwrap();assert!(!s.view.dirty);assert_eq!(fs::read(&output).unwrap(),b"edited");
  assert!(s.history("undo").unwrap().dirty);assert!(!s.history("redo").unwrap().dirty);
  assert!(s.save(&original).is_err());assert_eq!(fs::read(&original).unwrap(),b"original");
  // Explicit Save updates the source atomically; outside modifications stop it.
  s.original_stamp=file_stamp(&original);s.save_original().unwrap();assert_eq!(fs::read(&original).unwrap(),b"edited");assert!(!s.view.dirty);
  fs::write(&original,b"external change").unwrap();assert!(s.save_original().is_err());assert_eq!(fs::read(&original).unwrap(),b"external change");
 }
 #[test]
 fn office_failure_keeps_committed_snapshot_and_cleans_staging(){
  use std::io::Write;
  let temp=tempfile::tempdir().unwrap();let dir=temp.path().join("session");fs::create_dir(&dir).unwrap();let original=dir.join("original.pdf");fs::write(&original,b"preview").unwrap();
  let source=original.with_extension("docx");let mut z=zip::ZipWriter::new(fs::File::create(&source).unwrap());z.start_file("word/document.xml",zip::write::SimpleFileOptions::default()).unwrap();z.write_all(b"<document><r><t>Original</t></r></document>").unwrap();z.finish().unwrap();
  let mut s=Session{recovery:None,responses:bpdf_core::cache::Recent::new(8<<20,64),edit_lock:Default::default(),original_stamp:None,view:SessionView{format:"docx".into(),id:"test".into(),path:source.to_string_lossy().into(),name:"test.docx".into(),pages:1,bounds:json!([[0,0,100,100]]),outline:json!([]),revision:0,dirty:false,can_undo:false,can_redo:false},dir,versions:vec![original.clone()],cursor:0,password:String::new(),saved_cursor:0,page_revisions:Default::default(),revision_floor:0};
  let engine=Engine::new(temp.path().join("missing-runtime"));let cancel=fresh_cancel();assert!(s.office_edit(&engine,0,"New","text",&json!({}),0,&cancel).is_err());assert_eq!(s.view.revision,0);assert_eq!(s.office_page(0,"","").unwrap().items[0].text,"Original");assert_eq!(fs::read_dir(&s.dir).unwrap().count(),2);
  cancel.store(true,std::sync::atomic::Ordering::Relaxed);assert!(s.office_edit(&engine,0,"New","text",&json!({}),0,&cancel).is_err());assert_eq!(fs::read_dir(&s.dir).unwrap().count(),2);
 }

}

#[cfg(test)]
mod preview_tests {
 use super::*;
 #[test]
 #[ignore = "requires bundled native runtime"]
 fn edit_preview_preserves_document_and_reports_overflow() {
  let cache=tempfile::tempdir().unwrap();
  let engine=Engine::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources"));
  let source=cache.path().join("source.pdf");
  engine.request(json!({"action":"fixture","output":source,"pages":1}),&fresh_cancel()).unwrap();
  let mut session=Session::open(&engine,cache.path(),&source,String::new()).unwrap();
  let before=fs::read(session.current()).unwrap();
  let edit=json!({"kind":"text","insert":true,"page":0,"rect":[50,180,500,260],"size":18,"text":"Preview only","font":"Helvetica"});
  let image=session.preview_edit(&engine,edit.clone()).unwrap();
  assert!(fs::metadata(image).unwrap().len()>1000);
  assert_eq!(fs::read(session.current()).unwrap(),before);assert!(!session.view.dirty);assert_eq!(session.versions.len(),1);
  let mut overflow=edit;overflow["targetRect"]=json!([50,180,60,185]);
  assert!(session.preview_edit(&engine,overflow.clone()).unwrap_err().contains("TEXT_OVERFLOW"));
  assert_eq!(fs::read(session.current()).unwrap(),before);
  let files=fs::read_dir(&session.dir).unwrap().count();
  for _ in 0..3 {assert!(session.edit(&engine,overflow.clone()).is_err());}
  assert_eq!(fs::read_dir(&session.dir).unwrap().count(),files);
  assert_eq!(fs::read(session.current()).unwrap(),before);
  assert_eq!(session.view.revision,0);
 }
}

fn trim_render_cache(dir:&Path,keep:&Path){
 let mut entries=Vec::new();let mut bytes=0u64;
 for entry in fs::read_dir(dir).into_iter().flatten().flatten(){
  if !entry.file_name().to_string_lossy().starts_with("render-"){continue}
  if let Ok(meta)=entry.metadata(){bytes=bytes.saturating_add(meta.len());entries.push((entry.path(),meta.len(),meta.modified().ok()));}
 }
 if bytes<=96*1024*1024{return}entries.sort_unstable_by_key(|entry|entry.2);
 for(path,size,_)in entries{if bytes<=96*1024*1024{break}if path!=keep&&fs::remove_file(path).is_ok(){bytes=bytes.saturating_sub(size);}}
}

/// Serialize mutations, but never keep the session mutex during engine I/O.
pub fn apply_edit(document:&Arc<Mutex<Session>>,engine:&Engine,edit:Value,base:Option<u64>,cancel:&crate::engine::Cancel)->Result<SessionView,String>{
 let gate=document.lock().edit_lock.clone();
 let _mutation=loop{crate::engine::cancelled(cancel)?;if let Some(g)=gate.try_lock_for(std::time::Duration::from_millis(25)){break g}};
 let snapshot={let d=document.lock();if d.view.format!="pdf"{return Err("Use the Office content editor for this document".into())}if base.is_some_and(|r|!d.can_apply(&edit,r)){return Err("COLLAB_CONFLICT: document changed; refresh before editing".into())}d.snapshot(None)?};
 let stage=snapshot._lease.path().join("edited.pdf");
 let info=engine.request(json!({"action":"edit","input":snapshot.path,"password":snapshot.password,"output":stage,"edit":edit}),cancel)?;
 crate::engine::cancelled(cancel)?;
 let mut d=document.lock();
 if d.view.revision!=snapshot.view.revision{return Err("COLLAB_CONFLICT: document changed while editing".into())}
 let path=d.dir.join(format!("edit-{}.pdf",Uuid::new_v4()));fs::rename(stage,&path).map_err(|e|e.to_string())?;
 if let Err(e)=d.checkpoint(&path){let _=fs::remove_file(&path);return Err(e)}
 if d.saved_cursor>d.cursor{d.saved_cursor=usize::MAX;}
 let next=d.cursor+1;for old in d.versions.drain(next..){let _=fs::remove_file(old);}
 d.versions.push(path);d.cursor+=1;d.view.bounds=info["bounds"].clone();d.trim_history();d.update();
 if edit["kind"]=="widget"{d.revision_floor=d.view.revision;}else{let revision=d.view.revision;d.page_revisions.insert(edit["page"].as_u64().unwrap_or(0)as usize,revision);}
 Ok(d.view.clone())
}

struct PreparedOffice{snapshot:Snapshot,source:PathBuf,pdf:PathBuf,info:Value}
impl PreparedOffice{
 fn new(snapshot:Snapshot,engine:&Engine,item:usize,text:&str,kind:&str,style:&Value,cancel:&crate::engine::Cancel)->Result<Self,String>{
  let input=snapshot.office.as_ref().ok_or("Not an Office document")?;
  let source=snapshot._lease.path().join("edited").with_extension(&snapshot.view.format);let pdf=snapshot._lease.path().join("edited.pdf");
  engine.worker(json!({"mode":"office_edit","input":input,"output":source,"item":item,"text":text,"kind":kind,"style":style}),&[input],&[snapshot._lease.path()],cancel)?;
  crate::jobs::office_convert(engine,&source,&pdf,snapshot._lease.path(),"pdf",cancel)?;
  let info=engine.request(json!({"action":"info","input":pdf}),cancel)?;
  if info["pages"].as_u64().is_none(){return Err("Invalid Office preview".into())}
  Ok(Self{snapshot,source,pdf,info})
 }
 fn commit(self,session:&mut Session,cancel:&crate::engine::Cancel)->Result<SessionView,String>{
  crate::engine::cancelled(cancel)?;
  if session.view.revision!=self.snapshot.view.revision{return Err("Document changed. Reload before editing.".into())}
  let pdf=session.dir.join(format!("edit-{}.pdf",Uuid::new_v4()));let source=pdf.with_extension(&session.view.format);
  fs::rename(&self.source,&source).map_err(|e|e.to_string())?;
  if let Err(e)=fs::rename(&self.pdf,&pdf){let _=fs::remove_file(source);return Err(e.to_string())}
  if let Err(e)=session.checkpoint(&source){let _=fs::remove_file(&pdf);let _=fs::remove_file(&source);return Err(e)}
  if session.saved_cursor>session.cursor{session.saved_cursor=usize::MAX;}
  for old in session.versions.drain(session.cursor+1..){let _=fs::remove_file(old.with_extension(&session.view.format));let _=fs::remove_file(old);}
  session.versions.push(pdf);session.cursor+=1;session.view.pages=self.info["pages"].as_u64().unwrap()as usize;
  session.view.bounds=self.info["bounds"].clone();session.view.outline=self.info["outline"].clone();session.trim_history();session.update();Ok(session.view.clone())
 }
}
pub fn apply_office(document:&Arc<Mutex<Session>>,engine:&Engine,item:usize,text:&str,kind:&str,style:&Value,revision:u64,cancel:&crate::engine::Cancel)->Result<SessionView,String>{
 let gate=document.lock().edit_lock.clone();
 let _mutation=loop{crate::engine::cancelled(cancel)?;if let Some(g)=gate.try_lock_for(std::time::Duration::from_millis(25)){break g}};
 let snapshot=document.lock().snapshot(Some(revision))?;
 let prepared=PreparedOffice::new(snapshot,engine,item,text,kind,style,cancel)?;
 prepared.commit(&mut document.lock(),cancel)
}

/// The source is a private, already flushed file from the collaboration stream.
/// Parsing and staging are outside the session mutex. On any error both
/// temporary paths are dropped before the caller sees the failure.
pub fn adopt_received(
    session: &Mutex<Session>, engine: &Engine, source: &Path, name: String, revision: u64,
    stopped: impl Fn() -> bool,
) -> Result<SessionView,String> {
    let (dir,base) = {
        let current=session.lock();
        (current.dir.clone(),current.view.revision)
    };
    if revision < base || stopped() {return Err("Session changed".into())}
    let info=engine.info(source,"")?;
    let pages=info["pages"].as_u64().filter(|p|(1..=20000).contains(p)).ok_or("Invalid snapshot")? as usize;
    let staged=tempfile::Builder::new().suffix(".pdf").tempfile_in(dir).map_err(|_|"Cannot stage snapshot")?.into_temp_path();
    fs::remove_file(&staged).map_err(|_|"Cannot stage snapshot")?;
    fs::rename(source,&staged).map_err(|_|"Cannot adopt snapshot")?;
    let mut doc=session.lock();
    if doc.view.revision!=base || stopped() {return Err("Session changed".into())}
    doc.checkpoint(&staged)?;
    let target=staged.keep().map_err(|_|"Cannot keep snapshot")?;
    let old=std::mem::replace(&mut doc.versions,vec![target]);
    doc.responses.clear();
    doc.cursor=0;
    doc.saved_cursor=usize::MAX;
    doc.password.clear();
    doc.view.name=name;
    doc.view.pages=pages;
    doc.view.bounds=info["bounds"].clone();
    doc.view.outline=info["outline"].clone();
    doc.view.revision=revision;
    doc.revision_floor=revision;
    doc.page_revisions.clear();
    doc.view.dirty=true;
    doc.view.can_undo=false;
    doc.view.can_redo=false;
    let view=doc.view.clone();
    drop(doc);
    for path in old {let _=fs::remove_file(path);}
    Ok(view)
}
