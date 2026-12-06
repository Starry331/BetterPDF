//! The privileged spooler receives pixels only. All PDF parsing stays isolated.
use std::{fs::File,io::Read,path::Path};
fn validate_pixels(path:&Path)->Result<(),String>{
 let mut file=File::open(path).map_err(|_|"Missing print page")?;let mut header=[0u8;12];
 file.read_exact(&mut header).map_err(|_|"Incomplete print page")?;
 if &header[..4]!=b"BPD1"{return Err("Invalid print page".into())}
 let w=u32::from_le_bytes(header[4..8].try_into().unwrap())as u64;let h=u32::from_le_bytes(header[8..12].try_into().unwrap())as u64;
 if w==0||h==0||w*h>40_000_000{return Err("Print page exceeds pixel budget".into())}
 let size=12+((w*3+3)&!3)*h;
 if size>128*1024*1024||file.metadata().map_err(|_|"Invalid print page")?.len()!=size{return Err("Invalid print page length".into())}Ok(())
}
#[cfg(windows)]
pub fn print(engine:&crate::engine::Engine,snapshot:&crate::documents::Snapshot,cancel:&crate::engine::Cancel)->Result<(),String>{
 use std::{fs,process::{Command,Stdio},thread,time::{Duration,Instant}};
 let workspace=tempfile::tempdir().map_err(|_|"Cannot create print workspace")?;
 let secret=workspace.path().join("password");fs::write(&secret,&snapshot.password).map_err(|_|"Cannot prepare print request")?;
 let cancel_path=workspace.path().join("cancel");
 struct Broker{child:std::process::Child,cancel:std::path::PathBuf}
 impl Drop for Broker{fn drop(&mut self){
  let _=fs::write(&self.cancel,b"cancel");let deadline=Instant::now()+Duration::from_millis(1500);
  loop{if self.child.try_wait().ok().flatten().is_some(){return}if Instant::now()>=deadline{break}thread::sleep(Duration::from_millis(20));}
  let _=self.child.kill();let _=self.child.wait();
 }}
 // This small trusted broker links only system printing libraries; it cannot parse PDF.
 let mut command=Command::new(engine.tool("bpdf-print")?);command.arg(workspace.path()).arg(snapshot.view.pages.to_string());
 command.current_dir(workspace.path());
 use std::os::windows::process::CommandExt;command.creation_flags(0x08000000);
 command.env_clear();for key in ["SystemRoot","WINDIR"]{if let Some(value)=std::env::var_os(key){command.env(key,value);}}
 command.env("TEMP",workspace.path()).env("TMP",workspace.path()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
 let mut broker=Broker{child:command.spawn().map_err(|_|"Could not open print dialog")?,cancel:cancel_path};
 let started=Instant::now();let mut previous=None;
 loop{
  crate::engine::cancelled(cancel)?;
  if let Some(status)=broker.child.try_wait().map_err(|_|"Print process failed")?{return if status.success(){Ok(())}else{Err("Printing did not complete".into())}}
  if started.elapsed()>Duration::from_secs(1800){return Err("Printing timed out".into())}
  let request=workspace.path().join("request");
  if request.is_file(){
   let mut bytes=Vec::new();File::open(&request).map_err(|_|"Invalid print request")?.take(32).read_to_end(&mut bytes).map_err(|_|"Invalid print request")?;
   let page=std::str::from_utf8(&bytes).ok().and_then(|s|s.parse::<usize>().ok()).filter(|p|*p<snapshot.view.pages).ok_or("Invalid print page")?;
   if previous.is_some_and(|p|page<=p){return Err("Repeated print page request".into())}previous=Some(page);
   fs::remove_file(&request).map_err(|_|"Cannot consume print request")?;
   let staged=workspace.path().join("pending.bpd");
   let mut renderer=engine.command("bpdf-render",&[&snapshot.path,&secret],&[&staged])?;
   renderer.arg(&snapshot.path).arg(&secret).arg(page.to_string()).arg("4").arg(&staged);
   engine.execute(renderer,cancel,120)?;validate_pixels(&staged)?;crate::engine::cancelled(cancel)?;
   fs::rename(staged,workspace.path().join("page.bpd")).map_err(|_|"Cannot deliver print page")?;
  }
  thread::sleep(Duration::from_millis(20));
 }
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]
 #[ignore = "requires bundled native runtime"]
 fn isolated_renderer_delivers_bounded_pixels_without_pdf_in_spooler(){
  let engine=crate::engine::Engine::new(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources"));
  let temp=tempfile::tempdir().unwrap();let input=temp.path().join("中文文档.pdf");let output=temp.path().join("page.bpd");let secret=temp.path().join("password");
  std::fs::write(&secret,b"").unwrap();let cancel=crate::engine::fresh_cancel();
  engine.request(serde_json::json!({"action":"fixture","output":input,"pages":1}),&cancel).unwrap();
  let original=std::fs::read(&input).unwrap();
  let mut command=engine.command("bpdf-render",&[&input,&secret],&[&output]).unwrap();
  command.arg(&input).arg(&secret).arg("0").arg("2").arg(&output);
  engine.execute(command,&cancel,30).unwrap();validate_pixels(&output).unwrap();
  assert_eq!(std::fs::read(&input).unwrap(),original);
  let bytes=std::fs::read(output).unwrap();assert!(bytes[12..].iter().any(|v|*v==0));assert!(bytes[12..].iter().any(|v|*v==255));
 }
 #[test]fn reject_truncated_oversized_and_trailing_pixel_data(){
  let temp=tempfile::tempdir().unwrap();let path=temp.path().join("page.bpd");let mut bytes=b"BPD1".to_vec();bytes.extend(1u32.to_le_bytes());bytes.extend(1u32.to_le_bytes());bytes.extend([0u8;4]);
  std::fs::write(&path,&bytes).unwrap();assert!(validate_pixels(&path).is_ok());
  bytes.push(0);std::fs::write(&path,&bytes).unwrap();assert!(validate_pixels(&path).is_err());
  bytes.truncate(12);std::fs::write(&path,&bytes).unwrap();assert!(validate_pixels(&path).is_err());
  bytes[4..8].copy_from_slice(&u32::MAX.to_le_bytes());std::fs::write(&path,&bytes).unwrap();assert!(validate_pixels(&path).is_err());
 }
}
