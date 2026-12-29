//! Windows worker launch. Security capabilities and handle inheritance are set
//! before the suspended process can execute; there is no unrestricted fallback.
use std::{collections::{BTreeMap,HashSet}, ffi::{OsStr,OsString}, fs::File, io, mem::{size_of,zeroed}, os::windows::{ffi::OsStrExt,io::{AsRawHandle,FromRawHandle,OwnedHandle},process::ExitStatusExt}, path::{Path,PathBuf}, process::{Command,ExitStatus}, ptr::{null,null_mut}, sync::{LazyLock,Mutex}};
use windows_sys::Win32::{Foundation::*, Security::{*,Authorization::*,Isolation::*}, Storage::FileSystem::*, System::Threading::*};

fn wide(value:&OsStr)->Result<Vec<u16>,String>{let mut out:Vec<u16>=value.encode_wide().collect();if out.contains(&0){return Err("Invalid NUL in worker launch".into())}out.push(0);Ok(out)}
fn error()->String{format!("Windows containment failed: {}",io::Error::last_os_error())}
fn checked(code:u32)->Result<(),String>{if code==0{Ok(())}else{Err(format!("Windows containment failed: {}",io::Error::from_raw_os_error(code as i32)))}}
struct Local(*mut std::ffi::c_void);
impl Drop for Local{fn drop(&mut self){unsafe{LocalFree(self.0);}}}
struct Sid(PSID);
impl Drop for Sid{fn drop(&mut self){unsafe{FreeSid(self.0);}}}
static ACL_LOCK:Mutex<()>=Mutex::new(());
static RUNTIME_ACCESS:LazyLock<Mutex<HashSet<PathBuf>>>=LazyLock::new(||Mutex::new(HashSet::new()));

fn has_runtime_grant(acl: *const ACL, sid: PSID, rights: u32) -> bool {
    if acl.is_null() { return false; }
    let mut count = 0;
    let mut entries = null_mut();
    // The ACL comes from GetNamedSecurityInfoW. The returned entries and
    // trustee SIDs are owned by one LocalFree allocation for this call.
    unsafe {
        if GetExplicitEntriesFromAclW(acl, &mut count, &mut entries) != 0 || entries.is_null() {
            return false;
        }
        let _entries = Local(entries.cast());
        std::slice::from_raw_parts(entries, count as usize).iter().any(|entry| {
            let propagation = SUB_CONTAINERS_AND_OBJECTS_INHERIT;
            entry.grfAccessMode == GRANT_ACCESS
                && entry.grfAccessPermissions & rights == rights
                && entry.grfInheritance & propagation == propagation
                && entry.grfInheritance & (INHERIT_ONLY_ACE | NO_PROPAGATE_INHERIT_ACE) == 0
                && entry.Trustee.TrusteeForm == TRUSTEE_IS_SID
                && !entry.Trustee.ptstrName.is_null()
                && EqualSid(entry.Trustee.ptstrName.cast(), sid) != 0
        })
    }
}

fn access(path:&Path,sid:PSID,rights:u32,remove:bool,runtime:bool)->Result<(),String>{unsafe{
 let _guard=ACL_LOCK.lock().map_err(|_|"ACL lock unavailable")?;
 let name=wide(path.as_os_str())?;let mut old=null_mut();let mut descriptor=null_mut();
 checked(GetNamedSecurityInfoW(name.as_ptr(),SE_FILE_OBJECT,DACL_SECURITY_INFORMATION,null_mut(),null_mut(),&mut old,null_mut(),&mut descriptor))?;
 let _descriptor=Local(descriptor);
 // Setting an inheritable DACL traverses the entire runtime. Avoid applying
 // the same grant on every application or command-line process startup.
 if runtime && !remove && has_runtime_grant(old,sid,rights) {return Ok(())}
 let mut entry:EXPLICIT_ACCESS_W=zeroed();
 entry.grfAccessPermissions=rights;entry.grfAccessMode=if remove{REVOKE_ACCESS}else{GRANT_ACCESS};
 entry.grfInheritance=if path.is_dir(){SUB_CONTAINERS_AND_OBJECTS_INHERIT}else{NO_INHERITANCE};
 entry.Trustee.TrusteeForm=TRUSTEE_IS_SID;entry.Trustee.TrusteeType=TRUSTEE_IS_UNKNOWN;entry.Trustee.ptstrName=sid as *mut u16;
 let mut acl=null_mut();checked(SetEntriesInAclW(1,&entry,old,&mut acl))?;let _acl=Local(acl as _);
 checked(SetNamedSecurityInfoW(name.as_ptr(),SE_FILE_OBJECT,DACL_SECURITY_INFORMATION,null_mut(),null_mut(),acl,null()))
}}
fn low_integrity(path:&Path)->Result<(),String>{unsafe{
 let sddl=wide(OsStr::new("S:(ML;OICI;NW;;;LW)"))?;let mut descriptor=null_mut();
 if ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(),1,&mut descriptor,null_mut())==0{return Err(error())}
 let _descriptor=Local(descriptor);let mut present=0;let mut defaulted=0;let mut sacl=null_mut();
 if GetSecurityDescriptorSacl(descriptor,&mut present,&mut sacl,&mut defaulted)==0||present==0{return Err(error())}
 checked(SetNamedSecurityInfoW(wide(path.as_os_str())?.as_ptr(),SE_FILE_OBJECT,LABEL_SECURITY_INFORMATION,null_mut(),null_mut(),null(),sacl))
}}
fn local_path(path:&Path)->Result<PathBuf,String>{
 let path=path.canonicalize().map_err(|_|"Worker file is unavailable")?;
 let name=path.to_string_lossy();
 if name.starts_with("\\\\?\\UNC\\")||name.starts_with("\\\\")&&!name.starts_with("\\\\?\\"){return Err("Worker inputs must be staged on a local disk".into())}
 Ok(path)
}
fn runtime_access(resources:&Path)->Result<(),String>{
 let root=local_path(resources)?;let mut ready=RUNTIME_ACCESS.lock().map_err(|_|"Runtime ACL lock unavailable")?;
 if ready.contains(&root){return Ok(())}
 unsafe{
  let mut sid=null_mut();if ConvertStringSidToSidW(wide(OsStr::new("S-1-15-2-1"))?.as_ptr(),&mut sid)==0{return Err(error())}
  let _sid=Local(sid);access(&root,sid,FILE_GENERIC_READ|FILE_GENERIC_EXECUTE,false,true)?;
 }
 // Only public, read-only bundled code receives this shared grant, never user data.
 ready.insert(root);Ok(())
}
pub fn inside_container()->Result<bool,String>{unsafe{
 let mut token=null_mut();if OpenProcessToken(GetCurrentProcess(),TOKEN_QUERY,&mut token)==0{return Err(error())}
 let token=OwnedHandle::from_raw_handle(token as _);let mut value=0u32;let mut size=0;
 if GetTokenInformation(token.as_raw_handle() as _,TokenIsAppContainer,&mut value as *mut _ as _,4,&mut size)==0{return Err(error())}Ok(value!=0)
}}
struct Container { name:Vec<u16>, sid:Sid, grants:Vec<PathBuf> }
impl Container{
 fn create(resources:&Path,read:&[PathBuf],write:&[PathBuf],temp:&Path,cancel:&bpdf_core::Cancel)->Result<Self,String>{
  runtime_access(resources)?;
  bpdf_core::cancelled(cancel)?;
  let package=format!("BPDF.Worker.{}",uuid::Uuid::new_v4().simple());
  // GetTempPath in native child processes resolves relative to our private
  // LOCALAPPDATA. Create that path before granting the container access.
  std::fs::create_dir_all(temp.join("Packages").join(&package).join("AC").join("Temp"))
   .map_err(|_|"Cannot prepare isolated application scratch directory")?;
  let name=wide(OsStr::new(&package))?;let mut sid=null_mut();
  let result=unsafe{CreateAppContainerProfile(name.as_ptr(),name.as_ptr(),name.as_ptr(),null(),0,&mut sid)};
  if result<0{return Err(format!("Could not create isolated worker ({result:#x})"))}
  let mut container=Self{name,sid:Sid(sid),grants:Vec::new()};
  for path in read{bpdf_core::cancelled(cancel)?;container.grant(&local_path(path)?,false)?;}
  for path in write{
   bpdf_core::cancelled(cancel)?;
   if !path.exists(){File::options().write(true).create_new(true).open(path).map_err(|_|"Could not stage worker output")?;}
   container.grant(&local_path(path)?,true)?;
  }
  container.grant(&local_path(temp)?,true)?;Ok(container)
 }
 fn grant(&mut self,path:&Path,write:bool)->Result<(),String>{
  access(path,self.sid.0,if write{FILE_GENERIC_READ|FILE_GENERIC_WRITE|FILE_GENERIC_EXECUTE|DELETE}else{FILE_GENERIC_READ|FILE_GENERIC_EXECUTE},false,false)?;
  self.grants.push(path.to_owned());if write{low_integrity(path)?;}Ok(())
 }
}
impl Drop for Container{fn drop(&mut self){
 for path in self.grants.iter().rev(){let _=access(path,self.sid.0,0,true,false);}
 unsafe{DeleteAppContainerProfile(self.name.as_ptr());}
}}

/// Implements the CRT quoting rules, including trailing backslashes and embedded quotes.
fn quote(value:&OsStr)->Result<Vec<u16>,String>{
 let units=wide(value)?;let mut out=vec![34];let mut slashes=0;
 for &unit in &units[..units.len()-1]{if unit==92{slashes+=1;continue}out.extend(std::iter::repeat_n(92,if unit==34{slashes*2+1}else{slashes}));slashes=0;out.push(unit);}
 out.extend(std::iter::repeat_n(92,slashes*2));out.push(34);Ok(out)
}
struct Attributes { storage:Vec<usize>, initialized:bool }
impl Attributes{
 fn new(count:u32)->Result<Self,String>{unsafe{
  let mut bytes=0;InitializeProcThreadAttributeList(null_mut(),count,0,&mut bytes);
  let mut value=Self{storage:vec![0;bytes.div_ceil(size_of::<usize>())],initialized:false};
  if InitializeProcThreadAttributeList(value.ptr(),count,0,&mut bytes)==0{return Err(error())}value.initialized=true;Ok(value)
 }}
 fn ptr(&mut self)->LPPROC_THREAD_ATTRIBUTE_LIST{self.storage.as_mut_ptr() as _}
 unsafe fn set<T>(&mut self,key:u32,value:&T)->Result<(),String>{
  if UpdateProcThreadAttribute(self.ptr(),0,key as usize,value as *const _ as _,size_of::<T>(),null_mut(),null())==0{Err(error())}else{Ok(())}
 }
}
impl Drop for Attributes{fn drop(&mut self){if self.initialized{unsafe{DeleteProcThreadAttributeList(self.ptr());}}}}
fn inherited(file:&File)->Result<OwnedHandle,String>{unsafe{
 let mut target=null_mut();let process=GetCurrentProcess();
 if DuplicateHandle(process,file.as_raw_handle() as _,process,&mut target,0,1,DUPLICATE_SAME_ACCESS)==0{return Err(error())}
 Ok(OwnedHandle::from_raw_handle(target as _))
}}
pub struct Process { handle:OwnedHandle, initial_thread:OwnedHandle, id:u32, _container:Option<Container> }
impl AsRawHandle for Process{fn as_raw_handle(&self)->std::os::windows::io::RawHandle{self.handle.as_raw_handle()}}
impl Process{
 pub fn id(&self)->u32{self.id}
 pub fn resume_initial_thread(&self)->io::Result<()>{
  let suspended=unsafe{ResumeThread(self.initial_thread.as_raw_handle() as _)};
  if suspended==u32::MAX{return Err(io::Error::last_os_error())}
  if suspended!=1{return Err(io::Error::other("Unexpected worker suspension count"))}
  Ok(())
 }
 pub fn try_wait(&mut self)->io::Result<Option<ExitStatus>>{unsafe{
  match WaitForSingleObject(self.as_raw_handle() as _,0){WAIT_OBJECT_0=>self.wait().map(Some),WAIT_TIMEOUT=>Ok(None),_=>Err(io::Error::last_os_error())}
 }}
 pub fn wait(&mut self)->io::Result<ExitStatus>{unsafe{
  if WaitForSingleObject(self.as_raw_handle() as _,INFINITE)==WAIT_FAILED{return Err(io::Error::last_os_error())}
  let mut code=0;if GetExitCodeProcess(self.as_raw_handle() as _,&mut code)==0{return Err(io::Error::last_os_error())}Ok(ExitStatus::from_raw(code))
 }}
 pub fn kill(&mut self)->io::Result<()>{unsafe{if TerminateProcess(self.as_raw_handle() as _,1)==0{Err(io::Error::last_os_error())}else{Ok(())}}}
}
impl Drop for Process{fn drop(&mut self){let _=self.kill();let _=self.wait();}}

pub fn spawn(cmd:&Command,resources:&Path,scope:Option<(&[PathBuf],&[PathBuf])>,out:&File,err:&File,temp:&Path,cancel:&bpdf_core::Cancel)->Result<Process,String>{
 let executable=PathBuf::from(cmd.get_program());
 let executable=if executable.is_absolute(){executable}else{
  if scope.is_some(){return Err("Isolated workers require an absolute executable path".into())}
  std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).map(|dir|dir.join(&executable)).find(|path|path.is_file()).ok_or("Trusted worker executable not found")?
 };
 let container=if let Some((read,write))=scope{if inside_container()?{None}else{Some(Container::create(resources,read,write,temp,cancel)?)}}else{None};
 bpdf_core::cancelled(cancel)?;
 let mut command=quote(cmd.get_program())?;for arg in cmd.get_args(){command.push(32);command.extend(quote(arg)?);}command.push(0);
 if command.len()>32767{return Err("Worker command exceeds Windows length limit".into())}
 let mut variables:BTreeMap<OsString,OsString>=std::env::vars_os().map(|(k,v)|(OsString::from(k.to_string_lossy().to_uppercase()),v)).collect();
 for(key,value)in cmd.get_envs(){let key=OsString::from(key.to_string_lossy().to_uppercase());if let Some(value)=value{variables.insert(key,value.into());}else{variables.remove(&key);}}
 let mut environment=Vec::<u16>::new();for(key,value)in variables{let mut line=key;line.push("=");line.push(value);environment.extend(wide(&line)?);}environment.push(0);
 // The nested parser cannot open the global NUL device in its AppContainer.
 // Give it EOF from a fresh file in the process-private scratch directory.
 let stdin_path=temp.join("stdin.empty");
 File::options().write(true).create_new(true).open(&stdin_path).map_err(|_|"Could not stage empty worker input")?;
 let input=File::open(&stdin_path).map_err(|_|"Could not open empty worker input")?;
 let input=inherited(&input)?;let stdout=inherited(out)?;let stderr=inherited(err)?;
 let handles=[input.as_raw_handle() as HANDLE,stdout.as_raw_handle() as HANDLE,stderr.as_raw_handle() as HANDLE];
 let capabilities=SECURITY_CAPABILITIES{AppContainerSid:container.as_ref().map_or(null_mut(),|c|c.sid.0),Capabilities:null_mut(),CapabilityCount:0,Reserved:0};
 let mut attributes=Attributes::new(if container.is_some(){2}else{1})?;
 unsafe{
  attributes.set(PROC_THREAD_ATTRIBUTE_HANDLE_LIST,&handles)?;
  if container.is_some(){attributes.set(PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,&capabilities)?;}
  let mut startup:STARTUPINFOEXW=zeroed();startup.StartupInfo.cb=size_of::<STARTUPINFOEXW>() as u32;startup.StartupInfo.dwFlags=STARTF_USESTDHANDLES;
  startup.StartupInfo.hStdInput=handles[0];startup.StartupInfo.hStdOutput=handles[1];startup.StartupInfo.hStdError=handles[2];startup.lpAttributeList=attributes.ptr();
  let directory=wide(cmd.get_current_dir().unwrap_or(temp).as_os_str())?;let program=wide(executable.as_os_str())?;let mut process:PROCESS_INFORMATION=zeroed();
  if CreateProcessW(program.as_ptr(),command.as_mut_ptr(),null(),null(),1,CREATE_NO_WINDOW|CREATE_SUSPENDED|CREATE_UNICODE_ENVIRONMENT|EXTENDED_STARTUPINFO_PRESENT,environment.as_ptr() as _,directory.as_ptr(),&startup.StartupInfo,&mut process)==0{return Err(error())}
  Ok(Process{initial_thread:OwnedHandle::from_raw_handle(process.hThread as _),handle:OwnedHandle::from_raw_handle(process.hProcess as _),id:process.dwProcessId,_container:container})
 }
}

#[cfg(test)]mod tests{
 use super::*;
 #[test]fn windows_command_arguments_are_quoted_without_shell_interpretation(){
  for(input,expected)in [("plain","\"plain\""),("a b","\"a b\""),("a\"b","\"a\\\"b\""),("a\\","\"a\\\\\"")]{assert_eq!(String::from_utf16(&quote(OsStr::new(input)).unwrap()).unwrap(),expected);}
  assert!(quote(OsStr::new("a\0b")).is_err());
 }
}
