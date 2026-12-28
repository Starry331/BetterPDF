//! Bundled, sandboxed Rust parser. No GUI, networking or user-output authority.
#[cfg(windows)]#[path="../windows_office.rs"]mod windows_office;
#[path="../office.rs"]mod office;
#[path="../engine.rs"]mod engine;
#[path="../jobs.rs"]mod jobs;
#[path="../export.rs"]mod export;
#[path="../caj.rs"]mod caj;
use serde_json::{json,Value};
use std::{fs,io::Read,path::{Path,PathBuf}};
fn run()->Result<Value,String>{
 let engine=engine::Engine::inside_worker(PathBuf::from(std::env::var_os("BPDF_RESOURCES").ok_or("Missing bundled resources")?))?;
 // Windows redirects GetTempPath inside AppContainer to a per-package
 // subdirectory. Use the parent's already authorized, per-process workspace.
 #[cfg(windows)]
 {
  let scratch=std::env::var_os("TMPDIR").map(PathBuf::from).filter(|p|p.is_absolute()&&p.is_dir()).ok_or("Missing private worker directory")?;
  tempfile::env::override_temp_dir(&scratch).map_err(|_|"Cannot select private worker directory")?;
 }
 let path=std::env::args_os().nth(1);
 #[cfg(windows)]
 let path=path.or_else(||std::env::var_os("BPDF_OFFICE_REQUEST"));
 let path=path.ok_or("Missing worker request")?;
 let mut bytes=Vec::new();fs::File::open(path).map_err(|_|"Missing worker request")?.take(1024*1024+1).read_to_end(&mut bytes).map_err(|_|"Unreadable worker request")?;
 if bytes.len()>1024*1024{return Err("Worker request exceeds limit".into())}
 let r:Value=serde_json::from_slice(&bytes).map_err(|_|"Invalid worker request")?;
 let input=||r["input"].as_str().map(Path::new).ok_or("Missing input");
 let output=||r["output"].as_str().map(Path::new).ok_or("Missing output");
 let cancel=engine::fresh_cancel();
 match r["mode"].as_str().unwrap_or(""){
  #[cfg(windows)]
  "office_convert"=>{
   windows_office::convert(&engine.resources,input()?,output()?,r["format"].as_str().ok_or("Missing Office format")?)?;
   Ok(json!({}))
  },
  "webp"=>{jobs::webp_to_png(input()?,output()?)?;Ok(json!({}))},
  "office_page"=>serde_json::to_value(office::page(input()?,r["offset"].as_u64().unwrap_or(0)as usize,r["query"].as_str().unwrap_or(""),r["part"].as_str().unwrap_or(""))?).map_err(|_|"Invalid Office response".into()),
  "office_edit"=>{office::edit(input()?,output()?,r["item"].as_u64().ok_or("Missing item")?as usize,r["text"].as_str().unwrap_or(""),r["kind"].as_str().unwrap_or("text"),&r["style"])?;Ok(json!({}))},
  "job"=>{
   let inputs=r["inputs"].as_array().ok_or("Missing inputs")?.iter().map(|v|v.as_str().map(PathBuf::from).ok_or("Invalid input")).collect::<Result<Vec<_>,_>>()?;
   let progress=r["progress"].as_str().map(PathBuf::from);let last=std::cell::Cell::new(std::time::Instant::now()-std::time::Duration::from_secs(1));
   let update=|value:f64,message:&str|{if r["tool"]!="compress"&&last.get().elapsed()<std::time::Duration::from_millis(100){return}last.set(std::time::Instant::now());if let Some(path)=&progress{let _=fs::write(path,json!({"progress":value,"message":message}).to_string());}};
   let (outputs,warnings,review)=jobs::run(&engine,r["tool"].as_str().ok_or("Missing tool")?,&inputs,output()?,&r["options"],&cancel,&update)?;
   Ok(json!({"outputs":outputs,"warnings":warnings,"review":review}))
  },
  _=>Err("Unsupported worker operation".into())
 }
}
fn main(){
 // A panic kills only this parser process. Never return panic payloads containing input.
 let result=std::panic::catch_unwind(run).unwrap_or_else(|_|Err("Document parser failed".into()));
 match result{Ok(result)=>println!("BPDF_RESULT:{}",json!({"ok":true,"result":result})),Err(error)=>{println!("BPDF_RESULT:{}",json!({"ok":false,"error":error}));std::process::exit(1)}}
}
