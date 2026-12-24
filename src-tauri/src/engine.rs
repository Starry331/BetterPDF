#[cfg(windows)]
#[path="windows_sandbox.rs"]
mod windows_sandbox;
use serde_json::{Value,json};
use std::{fs,io::{Read,Seek,SeekFrom},path::{Path,PathBuf},process::{Command,Stdio},sync::{Arc,atomic::{AtomicBool,Ordering}},thread,time::{Duration,Instant}};
use tempfile::NamedTempFile;

#[derive(Clone)]
pub struct Engine { pub resources:PathBuf, contained:bool }
pub use bpdf_core::{Cancel,fresh_cancel,cancelled};
impl Engine {
 pub fn new(resources:PathBuf)->Self{Self{resources,contained:false}}
 pub fn inside_worker(resources:PathBuf)->Result<Self,String>{
  #[cfg(target_os="macos")] {
   unsafe extern "C" {fn sandbox_check(pid:libc::pid_t,operation:*const libc::c_char,filter:libc::c_int,...)->libc::c_int;}
   if unsafe{sandbox_check(libc::getpid(),std::ptr::null(),0)}<=0{return Err("Document worker requires an OS sandbox".into())}
  }
  #[cfg(windows)] if !windows_sandbox::inside_container()?{return Err("Document worker requires an AppContainer".into())}
  #[cfg(not(any(target_os="macos",windows)))] return Err("Unsupported worker platform".into());
  Ok(Self{resources,contained:true})
 }

 pub fn worker(&self,request:Value,reads:&[&Path],writes:&[&Path],cancel:&Cancel)->Result<Value,String>{self.worker_progress(request,reads,writes,cancel,&||{})}
 pub fn worker_progress(&self,request:Value,reads:&[&Path],writes:&[&Path],cancel:&Cancel,poll:&dyn Fn())->Result<Value,String>{
  let file=NamedTempFile::new().map_err(|_|"Could not stage worker request")?;
  let bytes=serde_json::to_vec(&request).map_err(|_|"Invalid worker request")?;
  if bytes.len()>1024*1024{return Err("Worker request exceeds limit".into())}
  fs::write(file.path(),bytes).map_err(|_|"Could not stage worker request")?;
  let mut inputs=reads.to_vec();inputs.push(file.path());
  let mut command=self.command("bpdf-worker",&inputs,writes)?;
  command.env("BPDF_RESOURCES",&self.resources);
  #[cfg(windows)]
  if request["mode"]=="office_convert"{
   // LibreOffice consumes process arguments. Keep the JSON request out of its open list.
   command.env("BPDF_OFFICE_REQUEST",file.path());
   if request["input"].as_str().and_then(|p|Path::new(p).extension()).and_then(|v|v.to_str()).is_some_and(|v|v.eq_ignore_ascii_case("ppt")||v.eq_ignore_ascii_case("pptx")){
    command.env("SAL_LOK_OPTIONS","unipoll");
   }
  }else{command.arg(file.path());}
  #[cfg(not(windows))]
  command.arg(file.path());
  #[cfg(all(windows,debug_assertions))]
  if std::env::var_os("BPDF_OFFICE_SMOKE").is_some(){command.env("BPDF_OFFICE_SMOKE","1");}
  let timeout=if request["mode"]=="office_convert"{
   command.env("SAL_DISABLE_OPENCL","1").env("SAL_DISABLESKIA","1");
   if cfg!(debug_assertions)&&std::env::var_os("BPDF_OFFICE_SMOKE").is_some(){35}else{150}
  }else{1800};
  let output=self.execute_progress(command,cancel,timeout,poll)?;
  let result=output.lines().rev().find_map(|line|line.strip_prefix("BPDF_RESULT:")).ok_or("Document worker returned no result")?;
  let value:Value=serde_json::from_str(result).map_err(|_|"Invalid document worker response")?;
  if value["ok"]==true{Ok(value["result"].clone())}else{Err(value["error"].as_str().unwrap_or("Document worker failed").into())}
 }
 pub fn tool(&self,name:&str)->Result<PathBuf,String>{
  let exe=if cfg!(windows){format!("{name}.exe")}else{name.to_string()};
  let mut candidates=vec![self.resources.join("runtime/bin").join(&exe)];
  if name=="soffice"{candidates.insert(0,if cfg!(target_os="macos"){self.resources.join("runtime/office/Contents/MacOS/soffice")}else{self.resources.join("runtime/office/program/soffice.com")});}
  candidates.into_iter().find(|p|p.is_file()).ok_or_else(||format!("Missing bundled component: {name}. Run npm run prepare:runtime before building."))
 }
 pub fn command(&self,name:&str,read:&[&Path],write:&[&Path])->Result<Command,String>{
  let mut c=Command::new(self.tool(name)?);
  c.env("BPDF_SCOPE_READ",serde_json::to_string(read).map_err(|e|e.to_string())?);
  c.env("BPDF_SCOPE_WRITE",serde_json::to_string(write).map_err(|e|e.to_string())?);
  c.env("TESSDATA_PREFIX",self.resources.join("runtime/tessdata"));c.env("GS_LIB",std::env::join_paths([self.resources.join("runtime/ghostscript/Resource/Init"),self.resources.join("runtime/ghostscript/lib"),self.resources.join("runtime/ghostscript/Resource/Font"),self.resources.join("runtime/ghostscript/fonts")]).map_err(|e|e.to_string())?);c.env("OMP_THREAD_LIMIT","2");
  #[cfg(target_os="macos")]
  if name=="soffice"{let fonts=self.resources.join("runtime/office/Contents/Resources/fontconfig");c.env("FONTCONFIG_FILE",fonts.join("fonts.conf")).env("FONTCONFIG_PATH",fonts);}
  #[cfg(unix)] {use std::os::unix::process::CommandExt;if !self.contained{c.process_group(0);}}
  #[cfg(windows)]{use std::os::windows::process::CommandExt;c.creation_flags(0x08000000);}
  Ok(c)
 }
 pub fn execute(&self,cmd:Command,cancel:&Cancel,timeout:u64)->Result<String,String>{self.execute_progress(cmd,cancel,timeout,&||{})}
 pub fn execute_progress(&self,mut cmd:Command,cancel:&Cancel,timeout:u64,poll:&dyn Fn())->Result<String,String>{
  cancelled(cancel)?;let mut out=NamedTempFile::new().map_err(|e|e.to_string())?;let mut err=NamedTempFile::new().map_err(|e|e.to_string())?;
  let private_temp=tempfile::tempdir().map_err(|e|e.to_string())?;
  harden_worker_environment(&mut cmd);
  #[cfg(windows)]
  if cmd.get_envs().any(|(key,_)|key=="BPDF_SCOPE_READ") {
   // Never search a document directory or inherited PATH for dependent DLLs.
   let system=PathBuf::from(std::env::var_os("SystemRoot").ok_or("Missing Windows system directory")?);
   cmd.env("PATH",std::env::join_paths([self.resources.join("runtime/bin"),system.join("System32"),system]).map_err(|e|e.to_string())?);
   cmd.current_dir(private_temp.path());
  }
  #[cfg(target_os="macos")]
  if !self.contained&&cmd.get_envs().any(|(key,_)|key=="BPDF_SCOPE_READ"){
   let scope=|name:&str|->Result<Vec<PathBuf>,String>{let value=cmd.get_envs().find(|(key,_)|*key==name).and_then(|(_,v)|v).and_then(|v|v.to_str()).ok_or("Missing worker scope")?;serde_json::from_str(value).map_err(|_|"Invalid worker scope".into())};
   let read=scope("BPDF_SCOPE_READ")?;let mut write=scope("BPDF_SCOPE_WRITE")?;write.extend([out.path().to_owned(),err.path().to_owned(),private_temp.path().to_owned()]);
   let profile=sandbox_profile(&self.resources,&read,&write)?;
   let mut wrapped=Command::new("/usr/bin/sandbox-exec");wrapped.args(["-p",&profile]).arg(cmd.get_program()).args(cmd.get_args());
   for(key,value)in cmd.get_envs(){if key=="BPDF_SCOPE_READ"||key=="BPDF_SCOPE_WRITE"{continue}if let Some(value)=value{wrapped.env(key,value);}else{wrapped.env_remove(key);}}
   // LibreOffice resolves paths relative to its inherited launch folder.
   // Never depend on read permission for the caller's working directory.
   wrapped.current_dir(private_temp.path());
   use std::os::unix::process::CommandExt;wrapped.process_group(0);cmd=wrapped;
  }
  #[cfg(windows)]
  let scope:Option<(Vec<PathBuf>,Vec<PathBuf>)>=if cmd.get_envs().any(|(key,_)|key=="BPDF_SCOPE_READ"){
   let read_scope=|name:&str|->Result<Vec<PathBuf>,String>{let value=cmd.get_envs().find(|(key,_)|*key==name).and_then(|(_,value)|value).and_then(|v|v.to_str()).ok_or("Missing worker scope")?;serde_json::from_str(value).map_err(|_|"Invalid worker scope".into())};
   Some((read_scope("BPDF_SCOPE_READ")?,read_scope("BPDF_SCOPE_WRITE")?))
  }else{None};
  cmd.env_remove("BPDF_SCOPE_READ").env_remove("BPDF_SCOPE_WRITE").env("TEMP",private_temp.path()).env("TMP",private_temp.path()).env("TMPDIR",private_temp.path()).env("XDG_CACHE_HOME",private_temp.path()).env("HOME",private_temp.path()).env("USERPROFILE",private_temp.path()).env("APPDATA",private_temp.path()).env("LOCALAPPDATA",private_temp.path());
  #[cfg(windows)]
  if self.contained{
   // The package's redirected AC/Temp directory belongs to the outer
   // AppContainer. Keep it reachable to native libraries in child processes.
   if let Some(root)=std::env::var_os("LOCALAPPDATA"){cmd.env("LOCALAPPDATA",root);}
  }
  cmd.stdin(Stdio::null()).stdout(out.reopen().map_err(|e|e.to_string())?).stderr(err.reopen().map_err(|e|e.to_string())?);
  #[cfg(windows)] {use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000004);}
  #[cfg(unix)] {use std::os::unix::process::CommandExt;if !self.contained{cmd.process_group(0);}}
  #[cfg(not(windows))]
  let process=cmd.spawn().map_err(|e|e.to_string())?;
  #[cfg(windows)]
  let process=windows_sandbox::spawn(&cmd,&self.resources,scope.as_ref().map(|(r,w)|(r.as_slice(),w.as_slice())),out.as_file(),err.as_file(),private_temp.path())?;
  let mut child=WorkerProcess(process,!self.contained);
  #[cfg(windows)]
  let _job=match windows_job::Job::attach(&child){Ok(job)=>job,Err(error)=>{let _=child.kill();let _=child.wait();return Err(error)}};
  let started=Instant::now();
  #[cfg(windows)]
  let mut check_start=cmd.get_envs().any(|(k,v)|k=="SAL_DISABLESKIA"&&v.is_some());
  let status=loop{
   poll();
   // Read a separate handle only once. Never disturb the worker's stdout
   // cursor or shorten the rendering budget after document loading starts.
   #[cfg(windows)]
   let startup_stalled=if check_start && started.elapsed()>=Duration::from_secs(15) {
    check_start=false;
    let mut bytes=Vec::new();
    out.reopen().and_then(|f|f.take(4096).read_to_end(&mut bytes)).is_ok()
     && office_phase(&String::from_utf8_lossy(&bytes))==Some("initialize")
   } else {false};
   #[cfg(not(windows))]
   let startup_stalled=false;
   let output_exceeded=out.as_file().metadata().map(|m|m.len()>32*1024*1024).unwrap_or(false)||err.as_file().metadata().map(|m|m.len()>8*1024*1024).unwrap_or(false);if cancel.load(Ordering::Relaxed)||startup_stalled||started.elapsed().as_secs()>timeout||output_exceeded{
   #[cfg(unix)] unsafe {if !self.contained{libc::kill(-(child.id() as i32),libc::SIGKILL);}}
   #[cfg(windows)] _job.terminate();
   let _=child.kill();let _=child.wait();
   if cancel.load(Ordering::Relaxed){return Err("CANCELLED".into())}
   if output_exceeded{return Err("Component output exceeded safety limit".into())}
   // Only known phase names may leave the process. Never expose diagnostic
   // text, paths, or document data from a failed conversion.
   #[cfg(windows)]
   {
    let mut bytes=Vec::new();
    if out.seek(SeekFrom::Start(0)).is_ok()&&out.take(4096).read_to_end(&mut bytes).is_ok(){
     let log=String::from_utf8_lossy(&bytes);
     if let Some(phase)=office_phase(&log){
      return Err(format!("Office timeout during {phase}"))
     }
    }
   }
   return Err("Operation timed out".into());

  }if let Some(s)=child.try_wait().map_err(|e|e.to_string())?{break s;}thread::sleep(worker_poll_interval(started.elapsed()));};
  let mut stdout=String::new();out.seek(SeekFrom::Start(0)).map_err(|e|e.to_string())?;out.take(32*1024*1024).read_to_string(&mut stdout).map_err(|e|e.to_string())?;
  #[cfg(windows)]
  if !status.success()&&!stdout.lines().any(|s|s.starts_with("BPDF_RESULT:")){
   if let Some(phase)=office_phase(&stdout){return Err(format!("Office worker stopped during {phase} ({})",status.code().unwrap_or(-1)))}
  }
  if !status.success(){let mut stderr=String::new();let _=err.seek(SeekFrom::Start(0));let _=err.take(4096).read_to_string(&mut stderr);if let Some(line)=stdout.lines().rev().find(|l|l.starts_with("BPDF_RESULT:")){if let Ok(v)=serde_json::from_str::<Value>(&line[12..]){return Err(v["error"].as_str().unwrap_or("PDF operation failed").into());}}return Err(format!("Component failed ({}): {}",status.code().unwrap_or(-1),stderr.chars().take(1000).collect::<String>()));}
  Ok(stdout)
 }
 pub fn request(&self,request:Value,cancel:&Cancel)->Result<Value,String>{
  if request["action"]=="edit"&&request["edit"]["kind"]=="image"{
   if let Some(path)=request["edit"]["path"].as_str().map(Path::new).filter(|p|p.extension().is_some_and(|ext|ext.eq_ignore_ascii_case("webp"))){
    let scratch=tempfile::tempdir().map_err(|_|"Cannot stage replacement image")?;
    let png=scratch.path().join("replacement.png");
    self.worker(json!({"mode":"webp","input":path,"output":png}),&[path],&[scratch.path()],cancel)?;
    let mut converted=request;
    converted["edit"]["path"]=json!(png);
    return self.request(converted,cancel)
   }
  }
  // MuPDF may delete and recreate a destination. An individual precreated
  // file grant cannot authorize this on Windows. Give the child only a fresh
  // sibling directory, then transfer the validated result in the parent.
  #[cfg(windows)]
  if !self.contained {
   if let Some(dest)=request["output"].as_str().map(PathBuf::from).filter(|p|!p.is_dir()){
    use std::os::windows::fs::MetadataExt;
    let parent=dest.parent().ok_or("Missing output directory")?;
    let dir=tempfile::tempdir_in(parent).map_err(|_|"Cannot prepare output folder")?;
    let stage=dir.path().join(dest.file_name().ok_or("Missing output name")?);
    let mut staged=request;
    staged["output"]=json!(stage);
    let response=self.request_scoped(staged,cancel,Some(dir.path()))?;
    cancelled(cancel)?;
    let meta=fs::symlink_metadata(&stage).map_err(|_|"Missing worker output")?;
    if !meta.is_file()||meta.file_attributes()&0x400!=0||meta.len()==0{return Err("Invalid worker output".into())}
    let mut source=fs::File::open(&stage).map_err(|_|"Cannot read worker result")?;
    let mut target=NamedTempFile::new_in(parent).map_err(|_|"Cannot stage worker result")?;
    std::io::copy(&mut source,&mut target).map_err(|_|"Cannot copy worker result")?;
    cancelled(cancel)?;
    if dest.is_file()&&dest.metadata().map(|m|m.len()==0).unwrap_or(false){
     target.persist(&dest).map_err(|_|"Cannot store rendered image")?;
    }else{
     target.persist_noclobber(&dest).map_err(|_|"Cannot store worker result")?;
    }
    return Ok(response)
   }
  }
  self.request_scoped(request,cancel,None)
 }
 fn request_scoped(&self,request:Value,cancel:&Cancel,output_dir:Option<&Path>)->Result<Value,String>{
  // MuPDF's document resource resolver expects slash-separated Windows paths.
  // Preserve native spelling on Unix, where a backslash can be a filename character.
  #[cfg(windows)]
  let request=worker_paths(request);
  if request["action"]=="render" && self.tool("bpdf-render").is_ok(){
   let password=NamedTempFile::new().map_err(|e|e.to_string())?;fs::write(password.path(),request["password"].as_str().unwrap_or("")).map_err(|e|e.to_string())?;
   let input=Path::new(request["input"].as_str().ok_or("Missing render input")?);let output=Path::new(request["output"].as_str().ok_or("Missing render output")?);let mut cmd=self.command("bpdf-render",&[input,password.path()],&[output_dir.unwrap_or(output)])?;cmd.arg(request["input"].as_str().ok_or("Missing render input")?).arg(password.path()).arg(request["page"].to_string()).arg(request["scale"].to_string()).arg(request["output"].as_str().ok_or("Missing render output")?);self.execute(cmd,cancel,120)?;return Ok(json!({}));
  }
  let file=NamedTempFile::new().map_err(|e|e.to_string())?;fs::write(file.path(),serde_json::to_vec(&request).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
  let mut reads=vec![file.path().to_owned()];let mut writes=Vec::new();
  if let Some(input)=request["input"].as_str(){reads.push(PathBuf::from(input));}
  if let Some(inputs)=request["inputs"].as_array(){for input in inputs{if let Some(input)=input.as_str(){reads.push(PathBuf::from(input));}}}
  if let Some(image)=request["edit"]["path"].as_str(){reads.push(PathBuf::from(image));}
  if let Some(base)=request["resourceRoot"].as_str(){reads.push(PathBuf::from(base));}
  for key in ["output","assetDir"]{if let Some(path)=request[key].as_str(){writes.push(if key=="output"{output_dir.unwrap_or(Path::new(path)).to_owned()}else{PathBuf::from(path)});}}
  let mut cmd=self.command("mutool",&reads.iter().map(PathBuf::as_path).collect::<Vec<_>>(),&writes.iter().map(PathBuf::as_path).collect::<Vec<_>>())?;cmd.arg("run").arg(self.resources.join("engine/worker.js")).arg(file.path());
  let out=self.execute(cmd,cancel,1800)?;let line=out.lines().rev().find_map(|l|l.strip_prefix("BPDF_RESULT:")).ok_or_else(||format!("Engine returned no result: {}",out.chars().take(200).collect::<String>()))?;
  let v:Value=serde_json::from_str(line).map_err(|e|e.to_string())?;if v["ok"]==true{Ok(v["result"].clone())}else{Err(v["error"].as_str().unwrap_or("PDF operation failed").into())}
 }
 pub fn info(&self,path:&Path,password:&str)->Result<Value,String>{self.request(json!({"action":"info","input":path,"password":password}),&fresh_cancel())}
}

// Every return path (including I/O errors) must reap the worker. Unix workers
// always have a private process group; Windows additionally owns a Job Object.
#[cfg(windows)]type Child=windows_sandbox::Process;
#[cfg(not(windows))]type Child=std::process::Child;
struct WorkerProcess(Child,bool);
impl std::ops::Deref for WorkerProcess{type Target=Child;fn deref(&self)->&Self::Target{&self.0}}
impl std::ops::DerefMut for WorkerProcess{fn deref_mut(&mut self)->&mut Self::Target{&mut self.0}}
impl Drop for WorkerProcess{fn drop(&mut self){
 #[cfg(unix)] unsafe{if self.1{libc::kill(-(self.0.id() as i32),libc::SIGKILL);}}
 let _=self.0.kill();let _=self.0.wait();
}}

// Keep worker configuration under application control, including when BPDF is
// launched from a shell with interpreter or dynamic-loader overrides.
#[cfg(windows)]
fn office_phase(log:&str)->Option<&str>{
 log.lines().rev().filter_map(|s|s.strip_prefix("BPDF_OFFICE:")).find(|s|matches!(*s,"initialize"|"load"|"export"|"close document"|"shutdown"))
}
fn harden_worker_environment(cmd:&mut Command) {
 // A document parser has no reason to inherit API keys, proxy credentials or
 // shell startup configuration. Explicit application-owned overrides survive.
 let explicit:std::collections::HashSet<_>=cmd.get_envs().map(|(key,_)|key.to_string_lossy().to_uppercase()).collect();
 for(key,_)in std::env::vars_os(){let upper=key.to_string_lossy().to_uppercase();if !explicit.contains(&upper)&&!matches!(upper.as_str(),"SYSTEMROOT"|"WINDIR"|"LANG"|"LC_ALL"|"TZ"){cmd.env_remove(key);}}
 for key in ["LD_PRELOAD","LD_LIBRARY_PATH","DYLD_INSERT_LIBRARIES","DYLD_LIBRARY_PATH","DYLD_FRAMEWORK_PATH","DYLD_FALLBACK_LIBRARY_PATH","GS_OPTIONS","GS_FONTPATH","PYTHONPATH","PYTHONHOME","PYTHONSTARTUP","UNO_PATH","URE_BOOTSTRAP"] {
  cmd.env_remove(key);
 }
}
fn worker_poll_interval(elapsed:Duration)->Duration {
 // Fast reads finish without paying the old fixed 30 ms polling delay. Long
 // conversions retain the lower wake-up rate and prompt cancellation.
 Duration::from_millis(if elapsed<Duration::from_millis(50){2}else if elapsed<Duration::from_millis(200){8}else{30})
}

#[cfg(target_os="macos")]
fn sandbox_profile(resources:&Path,read:&[PathBuf],write:&[PathBuf])->Result<String,String>{
 fn rule(path:&Path)->Result<String,String>{
  let resolved=if path.exists(){path.canonicalize()}else{path.parent().ok_or("Missing output directory")?.canonicalize().map(|p|p.join(path.file_name().unwrap_or_default()))}.map_err(|e|e.to_string())?;
  let kind=if resolved.is_dir(){"subpath"}else{"literal"};
  Ok(format!("({kind} {})",serde_json::to_string(&resolved.to_string_lossy()).map_err(|e|e.to_string())?))
 }
 let mut profile=String::from(r#"(version 1)(deny default)
 (allow file-read-metadata)(allow sysctl-read)(allow process-fork)
 (allow process-info* (target self))(allow signal (target same-sandbox))
 (allow mach-lookup (global-name "com.apple.cfprefsd.agent") (global-name "com.apple.cfprefsd.daemon") (global-name "com.apple.FontObjectsServer") (global-name "com.apple.system.logger"))
 (allow ipc-posix-shm-read-data (ipc-posix-name "apple.shm.notification_center"))
 (allow file-read-data (literal "/") (subpath "/System") (subpath "/usr/lib") (subpath "/Library/Fonts") (subpath "/dev") (subpath "/private/etc"))
 (allow file-write-data (literal "/dev/null"))
 (allow file-ioctl (subpath "/dev"))
 "#);
 profile+=&format!("(allow process-exec {})",rule(resources)?);

 let mut inputs=vec![resources.to_owned()];inputs.extend_from_slice(read);inputs.extend_from_slice(write);
 if let Some(home)=std::env::var_os("HOME"){let fonts=PathBuf::from(home).join("Library/Fonts");if fonts.exists(){inputs.push(fonts);}}
 for path in inputs{profile+=&format!("(allow file-read-data {})",rule(&path)?);let mut parent=path.parent();while let Some(dir)=parent{if let Ok(dir)=dir.canonicalize(){profile+=&format!("(allow file-read-data (literal {}))",serde_json::to_string(&dir.to_string_lossy()).map_err(|e|e.to_string())?);}parent=dir.parent();}}
 for path in write{profile+=&format!("(allow file-write* {})",rule(path)?);}
 Ok(profile)
}

pub fn selected_pages(spec:&str,count:usize,allow_all:bool)->Result<Vec<usize>,String>{
 let spec=spec.trim();
 if spec.is_empty()||spec=="all"{return if allow_all{if count>20000{return Err("Too many pages".into())}Ok((0..count).collect())}else{Err("Select at least one page".into())};}
 let mut out=Vec::new();for part in spec.split(','){let part=part.trim();let nums:Vec<_>=part.split('-').collect();if nums.len()>2||nums.iter().any(|n|!n.trim().bytes().all(|b|b.is_ascii_digit())){return Err("Invalid page range".into())}let a:usize=nums[0].trim().parse().map_err(|_|"Invalid page range")?;let b=if nums.len()==2{nums[1].trim().parse().map_err(|_|"Invalid page range")?}else{a};if a==0||b==0||a>count||b>count{return Err("Page out of range".into())}if a.abs_diff(b)>=20000-out.len(){return Err("Too many pages".into())}if a<=b{out.extend((a-1)..b)}else{out.extend(((b-1)..a).rev())}}
 Ok(out)
}

#[cfg(test)]mod tests{use super::*;#[test]fn ranges(){assert_eq!(selected_pages("3-1,2",3,true).unwrap(),vec![2,1,0,1]);assert!(selected_pages("0",3,true).is_err());assert!(selected_pages("4",3,true).is_err());assert!(selected_pages("",3,false).is_err());assert!(selected_pages("1--2",3,true).is_err());}}

#[cfg(all(test,unix))]
mod process_tests {
 use super::*;
 #[test]
 fn early_return_reaps_worker() {
  use std::os::unix::process::CommandExt;
  let mut command=Command::new("/bin/sleep");command.arg("30").process_group(0);
  let child=WorkerProcess(command.spawn().unwrap(),true);let pid=child.id() as i32;
  drop(child);
  let mut status=0;assert_eq!(unsafe{libc::waitpid(pid,&mut status,libc::WNOHANG)},-1);
  assert_eq!(std::io::Error::last_os_error().raw_os_error(),Some(libc::ECHILD));
 }
 #[test]
 fn worker_crash_is_reported_and_next_request_succeeds() {
  let engine=Engine::new(PathBuf::new());let cancel=fresh_cancel();
  let mut command=Command::new("/bin/sh");command.args(["-c","kill -KILL $$"]);
  assert!(engine.execute(command,&cancel,5).unwrap_err().contains("Component failed"));
  let mut healthy=Command::new("/usr/bin/printf");healthy.arg("ready");
  assert_eq!(engine.execute(healthy,&cancel,5).unwrap(),"ready");
 }
 #[test]
 fn cancellation_stops_running_process_promptly() {
  use std::os::unix::process::CommandExt;
  let engine=Engine::new(PathBuf::new());let cancel=fresh_cancel();let signal=cancel.clone();
  let thread=thread::spawn(move||{thread::sleep(Duration::from_millis(120));signal.store(true,Ordering::Relaxed);});
  let mut command=Command::new("/bin/sleep");command.arg("30").process_group(0);let start=Instant::now();
  assert_eq!(engine.execute(command,&cancel,60).unwrap_err(),"CANCELLED");assert!(start.elapsed()<Duration::from_secs(3));thread.join().unwrap();
 }
}

#[cfg(all(test,target_os="macos"))]
mod isolation_tests {
 use super::*;
 #[test]
 #[ignore = "requires bundled native runtime; run explicitly in native validation"]
 fn worker_cannot_read_unselected_files_or_follow_escaping_symlinks() {
  let engine=Engine::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources"));
  let allowed=tempfile::tempdir().unwrap();let outside=tempfile::tempdir().unwrap();
  let secret=outside.path().join("unselected.txt");fs::write(&secret,"unselected content").unwrap();
  let link=allowed.path().join("escape.txt");std::os::unix::fs::symlink(&secret,&link).unwrap();
  let input=allowed.path().join("input.txt");fs::write(&input,"selected content").unwrap();
  let output=allowed.path().join("result.txt");let forbidden=outside.path().join("result.txt");
  let script=allowed.path().join("probe.js");
  fs::write(&script,format!(r#"
   var selected=readFile({input});selected.save({output});
   function denied(path,write){{try{{if(write)selected.save(path);else readFile(path);return false;}}catch(e){{return true;}}}}
   if(!denied({secret},false)||!denied({link},false)||!denied({forbidden},true))quit(1);
   print('isolation passed');
  "#,input=json!(input),output=json!(output),secret=json!(secret),link=json!(link),forbidden=json!(forbidden))).unwrap();
  let mut command=engine.command("mutool",&[allowed.path()],&[allowed.path()]).unwrap();
  command.arg("run").arg(&script);
  assert!(engine.execute(command,&fresh_cancel(),30).unwrap().contains("isolation passed"));
  assert_eq!(fs::read(&output).unwrap(),b"selected content");assert!(!forbidden.exists());
 }
}

// Own the whole worker tree: cancellation, timeout and parent exit must not
// leave soffice.bin or OCR children behind. This is not a filesystem sandbox.
#[cfg(windows)]
mod windows_job {
 use std::{mem::size_of,os::windows::io::AsRawHandle};
 use super::windows_sandbox::Process as Child;
 use windows_sys::Win32::{Foundation::{CloseHandle,HANDLE},System::JobObjects::*};
 pub struct Job(HANDLE);
 impl Job {
  pub fn attach(child:&Child)->Result<Self,String>{unsafe{
   let handle=CreateJobObjectW(std::ptr::null(),std::ptr::null());
   if handle.is_null(){return Err(std::io::Error::last_os_error().to_string())}
   let job=Self(handle);let mut limits:JOBOBJECT_EXTENDED_LIMIT_INFORMATION=std::mem::zeroed();
   limits.BasicLimitInformation.LimitFlags=JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE|JOB_OBJECT_LIMIT_JOB_MEMORY;
   limits.JobMemoryLimit=1536*1024*1024;
   if SetInformationJobObject(handle,JobObjectExtendedLimitInformation,&limits as *const _ as *const _,size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32)==0||AssignProcessToJobObject(handle,child.as_raw_handle() as HANDLE)==0{return Err(std::io::Error::last_os_error().to_string())}
   // The child starts suspended so it cannot launch descendants before being
   // assigned to the job. Resume its initial thread only after containment.
   // CreateProcess returned the exact thread handle. No system-wide thread
   // enumeration or reopening handles from inside the container is needed.
   child.resume_initial_thread().map_err(|e|format!("Could not resume contained worker: {e}"))?;
   Ok(job)
  }}
  pub fn terminate(&self){unsafe{TerminateJobObject(self.0,1);}}
 }
 impl Drop for Job{fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
}

#[cfg(all(test,windows))]
mod windows_process_tests {
 use super::*;
 #[test]
 #[ignore = "launched by filesystem_and_network_are_denied"]
 fn isolated_probe(){
  if std::env::var_os("BPDF_PROBE_SELECTED").is_none(){return}
  let address=std::env::var("BPDF_PROBE_ADDRESS").unwrap().parse().unwrap();
  if std::env::var_os("BPDF_PROBE_NETWORK_CONTROL").is_some(){
   assert!(!windows_sandbox::inside_container().unwrap());
   std::net::TcpStream::connect_timeout(&address,Duration::from_secs(2)).unwrap();return
  }
  assert!(windows_sandbox::inside_container().unwrap());
  let selected=std::env::var_os("BPDF_PROBE_SELECTED").unwrap();
  let forbidden=std::env::var_os("BPDF_PROBE_FORBIDDEN").unwrap();
  let output=std::env::var_os("BPDF_PROBE_OUTPUT").unwrap();
  assert_eq!(fs::read(selected).unwrap(),b"selected");
  assert_eq!(fs::read(&forbidden).unwrap_err().kind(),std::io::ErrorKind::PermissionDenied);
  assert!(fs::write(&forbidden,b"changed").is_err());
  fs::write(output,b"isolated output").unwrap();
  let error=std::net::TcpStream::connect_timeout(&address,Duration::from_secs(2)).unwrap_err();
  // Windows can silently drop AppContainer traffic. The parent runs an identical
  // uncontained control and verifies no connection reaches the live listener.
  assert!(matches!(error.kind(),std::io::ErrorKind::PermissionDenied|std::io::ErrorKind::TimedOut),"{error}");
  println!("Contained network result: {:?}",error.kind());
 }
 #[test]
 fn filesystem_and_network_are_denied(){
  let temp=tempfile::tempdir().unwrap();let resources=temp.path().join("resources");fs::create_dir_all(resources.join("runtime/bin")).unwrap();
  let executable=resources.join("runtime/bin/probe.exe");fs::copy(std::env::current_exe().unwrap(),&executable).unwrap();
  let selected=temp.path().join("selected.txt");let forbidden=temp.path().join("private.txt");let output=temp.path().join("output.txt");
  fs::write(&selected,b"selected").unwrap();fs::write(&forbidden,b"private").unwrap();
  let listener=std::net::TcpListener::bind("127.0.0.1:0").unwrap();
  let engine=Engine::new(resources);
  let mut control=Command::new(&executable);
  control.args(["--exact","engine::windows_process_tests::isolated_probe","--ignored","--nocapture"]);
  control.env("BPDF_PROBE_SELECTED",&selected).env("BPDF_PROBE_NETWORK_CONTROL","1").env("BPDF_PROBE_ADDRESS",listener.local_addr().unwrap().to_string());
  assert!(engine.execute(control,&fresh_cancel(),30).unwrap().contains("1 passed"));
  listener.accept().unwrap();listener.set_nonblocking(true).unwrap();
  let mut command=engine.command("probe",&[&selected],&[&output]).unwrap();
  command.args(["--exact","engine::windows_process_tests::isolated_probe","--ignored","--nocapture"]);
  command.env("BPDF_PROBE_SELECTED",&selected).env("BPDF_PROBE_FORBIDDEN",&forbidden).env("BPDF_PROBE_OUTPUT",&output).env("BPDF_PROBE_ADDRESS",listener.local_addr().unwrap().to_string());
  let result=engine.execute(command,&fresh_cancel(),30).unwrap();assert!(result.contains("1 passed"),"{result}");
  assert_eq!(listener.accept().unwrap_err().kind(),std::io::ErrorKind::WouldBlock);
  assert_eq!(fs::read(output).unwrap(),b"isolated output");assert_eq!(fs::read(forbidden).unwrap(),b"private");
 }
 #[test]
 #[ignore = "launched by cancellation_and_crash_leave_the_engine_usable"]
 fn lifecycle_probe(){
  match std::env::var("BPDF_LIFECYCLE_MODE").as_deref(){
   Ok("sleep")=>thread::sleep(Duration::from_secs(30)),
   Ok("fail")=>std::process::exit(17),
   Ok("ready")=>println!("BPDF_WORKER_READY"),_=>{}
  }
 }
 fn lifecycle_command(mode:&str)->Command{
  let mut command=Command::new(std::env::current_exe().unwrap());
  command.args(["--exact","engine::windows_process_tests::lifecycle_probe","--ignored","--nocapture"]).env("BPDF_LIFECYCLE_MODE",mode);command
 }
 #[test]
 fn cancellation_and_crash_leave_the_engine_usable(){
  let engine=Engine::new(PathBuf::new());let signal=fresh_cancel();let cancel=signal.clone();
  let thread=thread::spawn(move||{thread::sleep(Duration::from_millis(150));signal.store(true,Ordering::Relaxed);});
  let sleeping=lifecycle_command("sleep");
  let start=Instant::now();assert_eq!(engine.execute(sleeping,&cancel,60).unwrap_err(),"CANCELLED");assert!(start.elapsed()<Duration::from_secs(5));thread.join().unwrap();
  assert!(engine.execute(lifecycle_command("fail"),&fresh_cancel(),10).unwrap_err().contains("(17)"));
  assert!(engine.execute(lifecycle_command("ready"),&fresh_cancel(),10).unwrap().contains("BPDF_WORKER_READY"));
 }
}

#[cfg(test)]
mod hardening_tests {
 use super::*;
 #[test]
 fn injected_worker_configuration_is_removed() {
  let mut cmd=Command::new("unused");
  cmd.env("GS_OPTIONS","-dNOSAFER").env("PYTHONPATH","untrusted").env("DYLD_INSERT_LIBRARIES","untrusted").env("TESSDATA_PREFIX","bundled-models");
  harden_worker_environment(&mut cmd);
  for key in ["GS_OPTIONS","PYTHONPATH","DYLD_INSERT_LIBRARIES"] {
   assert!(cmd.get_envs().any(|(k,v)|k==key&&v.is_none()));
  }
  assert!(cmd.get_envs().any(|(k,v)|k=="TESSDATA_PREFIX"&&v==Some(std::ffi::OsStr::new("bundled-models"))));
 }
 #[test]
 fn polling_favors_fast_reads_and_bounds_long_task_wakeups() {
  assert_eq!(worker_poll_interval(Duration::ZERO),Duration::from_millis(2));
  assert_eq!(worker_poll_interval(Duration::from_millis(100)),Duration::from_millis(8));
  assert_eq!(worker_poll_interval(Duration::from_secs(10)),Duration::from_millis(30));
 }
}

#[cfg(test)]
mod page_budget_tests {
 use super::*;
 #[test]
 fn rejects_excessive_ranges_before_allocating() {
  assert!(selected_pages("all", usize::MAX, true).is_err());
  assert!(selected_pages(&format!("1-{}", usize::MAX), usize::MAX, true).is_err());
  assert!(selected_pages(&format!("{}-1", usize::MAX), usize::MAX, true).is_err());
  assert!(selected_pages("1-20000,1", 20000, true).is_err());
  assert_eq!(selected_pages("1-20000", 20000, true).unwrap().len(), 20000);
  assert_eq!(selected_pages("all", 20000, true).unwrap().len(), 20000);
 }
}

#[cfg(any(windows,test))]
fn worker_paths(mut request:Value)->Value {
 fn slash(value:&mut Value){if let Some(path)=value.as_str(){
  let path=path.strip_prefix(r"\\?\").filter(|v|v.as_bytes().get(1)==Some(&b':')).unwrap_or(path);
  *value=Value::String(path.replace('\\',"/"));}}
 for key in ["input","output","assetDir","resourceRoot"]{if let Some(value)=request.get_mut(key){slash(value);}}
 if let Some(inputs)=request.get_mut("inputs").and_then(Value::as_array_mut){for input in inputs{slash(input);}}
 if let Some(path)=request.get_mut("edit").and_then(|e|e.get_mut("path")){slash(path);}
 request
}
#[cfg(test)]
mod worker_path_tests {
 use super::*;
 #[test]fn normalizes_windows_resource_paths_without_changing_content(){
  assert_eq!(worker_paths(json!({"input":r"\\?\D:\docs\report.pdf"}))["input"],"D:/docs/report.pdf");
  let r=worker_paths(json!({"input":r"C:\中文 文档\local.html","output":r"C:\out.pdf","inputs":[r"\\server\share\a.pdf"],"edit":{"path":r"C:\image.png","text":r"keep\text"},"password":r"keep\password"}));
  assert_eq!(r["input"],"C:/中文 文档/local.html");assert_eq!(r["inputs"][0],"//server/share/a.pdf");assert_eq!(r["edit"]["text"],r"keep\text");assert_eq!(r["password"],r"keep\password");
 }
}
