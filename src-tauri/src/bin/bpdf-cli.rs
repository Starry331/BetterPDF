//! Headless harness for reproducible integration checks. Shares the production pipeline.
#[path="../office.rs"]mod office;
#[path="../recovery.rs"]mod recovery;
#[path="../documents.rs"]mod documents;
#[path="../engine.rs"]mod engine;
#[path="../jobs.rs"]mod jobs;
#[path="../export.rs"]mod export;
#[path="../caj.rs"]mod caj;
use std::{path::PathBuf,fs};
use serde_json::{Value,json};
fn request_cancel(req:&Value)->engine::Cancel{
 let cancel=engine::fresh_cancel();
 if let Some(ms)=req["cancelAfterMs"].as_u64(){
  let flag=cancel.clone();
  std::thread::spawn(move||{std::thread::sleep(std::time::Duration::from_millis(ms));flag.store(true,std::sync::atomic::Ordering::Relaxed);});
 }
 cancel
}
fn run()->Result<Value,String>{let args:Vec<_>=std::env::args().collect();let req:Value=serde_json::from_slice(&fs::read(args.get(1).ok_or("Pass a request JSON file")?).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;let engine=engine::Engine::new(std::env::var_os("BPDF_RESOURCES").map(PathBuf::from).unwrap_or_else(||PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources")));if req["mode"]=="office"{let cache=tempfile::tempdir().map_err(|e|e.to_string())?;let mut session=documents::Session::open(&engine,cache.path(),PathBuf::from(req["input"].as_str().ok_or("input")?).as_path(),String::new())?;let before=session.office_page(0,"","")?;if let Some(item)=req["item"].as_u64(){session.office_edit(&engine,item as usize,req["text"].as_str().ok_or("text")?,req["kind"].as_str().unwrap_or("text"),&req["style"],0,&engine::fresh_cancel())?;session.save(PathBuf::from(req["output"].as_str().ok_or("output")?).as_path())?;}let mut history=Vec::new();if req["history"]==true{history.push(json!({"view":session.history("undo")?,"content":session.office_page(0,"","")?}));history.push(json!({"view":session.history("redo")?,"content":session.office_page(0,"","")?}));}if let Some(path)=req["previewOutput"].as_str(){fs::copy(session.current(),path).map_err(|e|e.to_string())?;}Ok(json!({"document":session.view,"before":before,"after":session.office_page(0,"","")?,"history":history}))}else if req["mode"]=="preview"{let inputs=req["inputs"].as_array().ok_or("Missing inputs")?.iter().map(|v|PathBuf::from(v.as_str().unwrap_or_default())).collect::<Vec<_>>();jobs::preview(&engine,req["tool"].as_str().ok_or("Missing tool")?,&inputs,&req["options"],&PathBuf::from(req["cache"].as_str().ok_or("Missing cache")?),request_cancel(&req))}else if req["mode"]=="job"{let inputs=req["inputs"].as_array().ok_or("Missing inputs")?.iter().map(|v|PathBuf::from(v.as_str().unwrap_or_default())).collect::<Vec<_>>();let cancel=request_cancel(&req);let (outputs,warnings,_)=jobs::run_isolated(&engine,req["tool"].as_str().ok_or("Missing tool")?,&inputs,&PathBuf::from(req["output"].as_str().ok_or("Missing output")?),&req["options"],&cancel,&|_,_|{})?;Ok(json!({"outputs":outputs,"warnings":warnings}))}else{engine.request(req,&engine::fresh_cancel())}}
fn main(){match run(){Ok(v)=>println!("{}",json!({"ok":true,"result":v})),Err(e)=>{println!("{}",json!({"ok":false,"error":e}));std::process::exit(1)}}}
