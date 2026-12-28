#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod lan_outbox;
mod document_search;
mod typing;mod recovery;mod printing;use bpdf_core::{scheduler,operations};mod images;mod lan_control;mod office;mod native_icon;mod native_menu;mod collaboration;mod engine;mod documents;mod jobs;mod export;mod caj;
use engine::{Engine,Cancel,fresh_cancel};
use documents::{Session,SessionView};
use jobs::Task;
use parking_lot::Mutex;
use serde_json::{Value,json};
use std::{collections::HashMap,path::PathBuf,sync::{Arc,mpsc,atomic::Ordering}};
use tauri::{Manager,Emitter,State};
// Keep the reader revision alive until both the dialog and any consumers
// have released it. Only entries created here can be released by the UI.
#[derive(Default)]
struct ToolInputs(Mutex<HashMap<PathBuf,Arc<documents::Snapshot>>>);
impl ToolInputs {
 fn retain(&self,paths:&[PathBuf])->Vec<Arc<documents::Snapshot>>{
  let inputs=self.0.lock();
  paths.iter().filter_map(|path|inputs.get(path).cloned()).collect()
 }
}
struct Job{_snapshots:Vec<Arc<documents::Snapshot>>,id:String,tool:String,inputs:Vec<PathBuf>,output:PathBuf,options:Value,cancel:Cancel}
struct AppState{recovery:PathBuf,tool_inputs:ToolInputs,scheduler:scheduler::Scheduler,images:Arc<images::Images>,client_connections:Mutex<HashMap<String,lan_control::Connections>>,operations:operations::Operations,hosts:Mutex<HashMap<String,collaboration::Host>>,clients:Mutex<HashMap<String,Arc<Mutex<collaboration::Client>>>>,engine:Engine,cache:PathBuf,docs:Mutex<HashMap<String,Arc<Mutex<Session>>>>,tasks:Arc<Mutex<Vec<Task>>>,cancels:Mutex<HashMap<String,Cancel>>,queue:mpsc::Sender<Job>}
fn doc(state:&AppState,id:&str)->Result<Arc<Mutex<Session>>,String>{state.docs.lock().get(id).cloned().ok_or_else(||"Document is closed".into())}
fn expose_document_image(state:&AppState,id:&str,path:&std::path::Path)->Result<String,String>{
 let documents=state.docs.lock();if !documents.contains_key(id){return Err("Document is closed".into())}state.images.register(&state.cache,path,id)
}
fn expose_tool_image(state:&AppState,value:&mut Value)->Result<(),String>{
 for key in ["image","original"]{if let Some(path)=value[key].as_str(){let token=state.images.register(&state.cache,&PathBuf::from(path),"tools")?;value[key]=json!(token);}}Ok(())
}
// Keep only open, opaque image grants. Do not retain the source path or the
// password in the task list. A failed comparison never invalidates a saved PDF.
fn compression_images(state:&AppState,job:&Job)->Result<Vec<String>,String>{
 let dir=tempfile::tempdir_in(&state.cache).map_err(|_|"No preview storage")?;
 let mut tokens=Vec::new();
 let owner=format!("compare-{}",job.id);
 for (i,file) in [&job.inputs[0],&job.output].into_iter().enumerate(){
    let path=dir.path().join(format!("page-{i}.png"));
    let password=job.options["password"].as_str().unwrap_or("");
    state.engine.request(json!({"action":"render","input":file,"password":password,"page":0,"scale":1.6,"output":path}),&job.cancel)?;
    tokens.push(state.images.register(&state.cache,&path,&owner)?);
 }
 Ok(tokens)
}
async fn blocking<T:Send+'static>(f:impl FnOnce()->Result<T,String>+Send+'static)->Result<T,String>{tauri::async_runtime::spawn_blocking(f).await.map_err(|e|e.to_string())?}
#[tauri::command]
async fn open_document(state:State<'_,AppState>,path:String,password:String)->Result<SessionView,String>{let engine=state.engine.clone();let cache=state.cache.clone();let mut session=blocking(move||Session::open(&engine,&cache,&PathBuf::from(path),password)).await?;session.recovery=Some(state.recovery.clone());let view=session.view.clone();state.operations.open(&view.id);state.docs.lock().insert(view.id.clone(),Arc::new(Mutex::new(session)));Ok(view)}
#[tauri::command]async fn office_content(state:State<'_,AppState>,id:String,offset:usize,query:String,part:String)->Result<Value,String>{
 let d=doc(&state,&id)?;let engine=state.engine.clone();let operation=state.operations.begin(&id,None)?;
 blocking(move||{let key=json!(["office",offset,query,part]).to_string();
 if let Some(bytes)=d.lock().cached(None,&key){operation.check()?;return serde_json::from_slice(&bytes).map_err(|_|"Invalid cached page".into())}
 let snapshot=d.lock().snapshot(None)?;let source=snapshot.office.as_ref().ok_or("Not an Office document")?;let result=engine.worker(json!({"mode":"office_page","input":source,"offset":offset,"query":query,"part":part}),&[source],&[],&operation.cancel)?;operation.check()?;
 if let Ok(bytes)=serde_json::to_vec(&result){d.lock().remember(snapshot.view.revision,key,bytes);}
 Ok(result)}).await
}
#[tauri::command]async fn edit_office(state:State<'_,AppState>,id:String,item:usize,text:String,kind:String,style:Value,revision:u64)->Result<SessionView,String>{let d=doc(&state,&id)?;let operation=state.operations.begin(&id,None)?;let engine=state.engine.clone();let cancel=operation.cancel.clone();{let mut cancels=state.cancels.lock();if cancels.contains_key(&id){return Err("An Office edit is already running".into())}cancels.insert(id.clone(),cancel.clone());}let result=blocking(move||{let view=documents::apply_office(&d,&engine,item,&text,&kind,&style,revision,&cancel)?;operation.check()?;Ok(view)}).await;state.cancels.lock().remove(&id);result}
#[tauri::command]fn close_document(state:State<AppState>,id:String){state.operations.close(&id);state.hosts.lock().remove(&id);if let Some(c)=state.client_connections.lock().remove(&id){c.close();}state.clients.lock().remove(&id);if let Some(session)=state.docs.lock().remove(&id){let mut session=session.lock();let _=session.forget();session.recovery=None;}state.images.close(&id);}
#[tauri::command]fn cancel_request(state:State<AppState>,request_id:String){state.operations.cancel(&request_id);}
#[tauri::command]async fn render_page(state:State<'_,AppState>,id:String,page:usize,scale:f64,revision:Option<u64>,thumbnail:Option<bool>,request_id:Option<String>)->Result<String,String>{
 let d=doc(&state,&id)?;let operation=state.operations.begin(&id,request_id)?;let engine=state.engine.clone();
 let scheduler=state.scheduler.clone();let path=blocking(move||{
 if let Some(hit)=d.lock().cached_render(revision,page,scale)?{operation.check()?;return Ok(hit)}
 let _permit=scheduler.acquire(scheduler::Lane::Render,thumbnail.unwrap_or(false),&operation.cancel)?;let snapshot=d.lock().snapshot(revision)?;let path=snapshot.render(&engine,page,scale,&operation.cancel)?;operation.check()?;Ok(path)}).await?;expose_document_image(&state,&id,&path)
}
#[tauri::command]async fn page_data(state:State<'_,AppState>,id:String,page:usize,include_chars:Option<bool>,revision:Option<u64>,request_id:Option<String>)->Result<Value,String>{
 let d=doc(&state,&id)?;let operation=state.operations.begin(&id,request_id)?;let engine=state.engine.clone();
 let scheduler=state.scheduler.clone();blocking(move||{let _permit=scheduler.acquire(scheduler::Lane::Text,false,&operation.cancel)?;let key=json!(["page",page,include_chars.unwrap_or(false)]).to_string();
 if let Some(bytes)=d.lock().cached(revision,&key){operation.check()?;return serde_json::from_slice(&bytes).map_err(|_|"Invalid cached page".into())}
 let s=d.lock().snapshot(revision)?;if page>=s.view.pages{return Err("Invalid page".into())}let data=engine.request(json!({"action":"page","input":s.path,"password":s.password,"page":page,"includeChars":include_chars.unwrap_or(false)}),&operation.cancel)?;operation.check()?;
 if let Ok(bytes)=serde_json::to_vec(&data){d.lock().remember(s.view.revision,key,bytes);}
 Ok(data)}).await
}
#[tauri::command]
async fn search_document(
    state: State<'_, AppState>,
    id: String,
    query: String,
    fuzzy: Option<bool>,
    revision: Option<u64>,
    request_id: Option<String>,
) -> Result<Value, String> {
    let session = doc(&state, &id)?;
    let operation = state.operations.begin(&id, request_id)?;
    let engine = state.engine.clone();
    let scheduler = state.scheduler.clone();
    blocking(move || {
        let _permit = scheduler.acquire(scheduler::Lane::Text, false, &operation.cancel)?;
        document_search::run(&engine, &session, &operation, revision, &query, fuzzy.unwrap_or(false))
    }).await
}
#[tauri::command]async fn preview_edit(state:State<'_,AppState>,id:String,edit:Value,revision:u64,request_id:Option<String>)->Result<String,String>{
 let d=doc(&state,&id)?;let operation=state.operations.begin(&id,request_id)?;let engine=state.engine.clone();
 let path=blocking(move||{let snapshot=d.lock().snapshot(Some(revision))?;let image=snapshot.preview_edit(&engine,edit,&operation.cancel)?;operation.check()?;Ok(image)}).await?;expose_document_image(&state,&id,&PathBuf::from(path))
}
#[tauri::command]async fn edit_document(state:State<'_,AppState>,id:String,edit:Value,expected_revision:Option<u64>)->Result<SessionView,String>{
 let document=doc(&state,&id)?;let operation=state.operations.begin(&id,None)?;let engine=state.engine.clone();let client=state.clients.lock().get(&id).cloned();let cache=state.cache.clone();
 blocking(move||{if let Some(client)=client{let mut client=client.lock();let base=expected_revision.ok_or("Missing revision")?;let snapshot=client.exchange(Some((edit,base)),&cache)?.ok_or("Missing edited snapshot")?;let result=documents::adopt_received(&document,&engine,&snapshot.path,snapshot.name,snapshot.revision,||client.connections.stopped());let _=std::fs::remove_file(&snapshot.path);if result.is_ok(){client.accepted(snapshot.revision);}result}else{documents::apply_edit(&document,&engine,edit,expected_revision,&operation.cancel)}}).await
}
#[tauri::command]async fn document_history(state:State<'_,AppState>,id:String,direction:String)->Result<SessionView,String>{if state.hosts.lock().contains_key(&id)||state.clients.lock().contains_key(&id){return Err("Undo is unavailable during collaboration. End the session to edit a local copy.".into())}let d=doc(&state,&id)?;let engine=state.engine.clone();blocking(move||{let mut d=d.lock();let old=d.cursor;match direction.as_str(){"undo" if old>0=>{},"redo" if old+1<d.versions.len()=>{},_=>return Err("No history in that direction".into())};let target=if direction=="undo"{old-1}else{old+1};let info=engine.info(&d.versions[target],&d.password)?;let _=d.history(&direction)?;d.view.pages=info["pages"].as_u64().ok_or("Invalid preview")?as usize;d.view.bounds=info["bounds"].clone();d.view.outline=info["outline"].clone();Ok(d.view.clone())}).await}
#[tauri::command]async fn save_original_document(state:State<'_,AppState>,id:String)->Result<(),String>{let doc=doc(&state,&id)?;blocking(move||doc.lock().save_original()).await}
#[tauri::command]async fn save_document(state:State<'_,AppState>,id:String,output:String)->Result<(),String>{let doc=doc(&state,&id)?;blocking(move||doc.lock().save(&PathBuf::from(output))).await}
// Only remove terminal rows the user actually saw. A job finishing during
// the round trip must stay visible. Never touch paths, files or cancel tokens.
fn remove_history(tasks:&mut Vec<Task>,ids:&[String]){
 tasks.retain(|task|!matches!(task.state.as_str(),"completed"|"failed"|"cancelled")||!ids.contains(&task.id));
}
#[tauri::command]
fn clear_task_history(state:State<AppState>,ids:Vec<String>)->Result<(),String>{
 if ids.len()>200{return Err("Too many task IDs".into())}
 remove_history(&mut state.tasks.lock(),&ids);
 for id in ids {state.images.close(&format!("compare-{id}"));}
 Ok(())
}
#[tauri::command]fn list_tasks(state:State<AppState>)->Vec<Task>{state.tasks.lock().clone()}
#[tauri::command]fn cancel_task(app:tauri::AppHandle,state:State<AppState>,id:String)->Result<Option<Task>,String>{
 let cancel=state.cancels.lock().get(&id).cloned();
 if let Some(cancel)=&cancel{cancel.store(true,Ordering::Release);}
 let task={let mut tasks=state.tasks.lock();tasks.iter_mut().find(|task|task.id==id).map(|task|{
  if task.state=="queued"{task.state="cancelled".into();task.message="Cancelled before starting".into();task.revision+=1;}
  else if task.state=="running"&&cancel.is_some(){task.message="Cancelling…".into();task.revision+=1;}
  task.clone()
 })};
 if let Some(task)=&task{let _=app.emit("task-updated",task);}
 if task.is_none()&&cancel.is_none(){return Err("Task not found; refresh the task list".into())}Ok(task)
}
#[tauri::command]fn capabilities(state:State<AppState>)->HashMap<String,bool>{["mutool","qpdf","tesseract","gs","soffice"].into_iter().map(|name|(name.into(),state.engine.tool(name).is_ok())).collect()}
#[tauri::command]fn submit_task(state:State<AppState>,tool:String,inputs:Vec<String>,output:String,options:Value)->Result<String,String>{
 if !jobs::TOOLS.contains(&tool.as_str()){return Err("Unknown tool".into())}if inputs.is_empty(){return Err("Choose input files".into())}let inputs=inputs.into_iter().map(|p|PathBuf::from(p).canonicalize().map_err(|e|e.to_string())).collect::<Result<Vec<_>,_>>()?;
 jobs::validate(&tool,&inputs,&options)?;if std::path::Path::new(&output).exists(){return Err("Output already exists. Choose a new name.".into())}let mut tasks=state.tasks.lock();if tasks.iter().filter(|t|t.state=="queued"||t.state=="running").count()>=32{return Err("Task queue is full (32). Wait for tasks to finish.".into())}while tasks.len()>=200{if let Some(i)=tasks.iter().position(|t|t.state!="queued"&&t.state!="running"){tasks.remove(i);}else{break;}}
 let id=uuid::Uuid::new_v4().to_string();let cancel=fresh_cancel();let task=Task{revision:0,input_bytes:None,output_bytes:None,id:id.clone(),tool:tool.clone(),state:"queued".into(),progress:0.,message:"Queued".into(),outputs:vec![],warnings:vec![]};
 tasks.push(task);state.cancels.lock().insert(id.clone(),cancel.clone());if state.queue.send(Job{_snapshots:state.tool_inputs.retain(&inputs),id:id.clone(),tool,inputs,output:PathBuf::from(output),options,cancel}).is_err(){tasks.pop();state.cancels.lock().remove(&id);return Err("Task queue unavailable".into())}Ok(id)
}
#[tauri::command]async fn watermark_suggestions(state:State<'_,AppState>,input:String,password:String)->Result<Value,String>{let engine=state.engine.clone();blocking(move||{jobs::validate("remove_watermark",&[PathBuf::from(&input)],&serde_json::json!({}))?;engine.request(serde_json::json!({"action":"watermark_suggestions","input":input,"password":password}),&engine::fresh_cancel())}).await}
#[tauri::command]async fn watermark_candidates(state:State<'_,AppState>,input:String,password:String,page:usize)->Result<Value,String>{
 let engine=state.engine.clone();let cache=state.cache.clone();let mut value=blocking(move||jobs::watermark_candidates(&engine,&PathBuf::from(input),&password,page,&cache)).await?;
 expose_tool_image(&state,&mut value)?;Ok(value)
}
#[tauri::command]async fn preview_task(state:State<'_,AppState>,tool:String,inputs:Vec<String>,options:Value,request_id:Option<String>)->Result<Value,String>{
 let operation=state.operations.begin("tools",request_id)?;
 let engine=state.engine.clone();let cache=state.cache.clone();
 let inputs=inputs.into_iter().map(PathBuf::from).collect::<Vec<_>>();
 let _leases=state.tool_inputs.retain(&inputs);
 let mut value=blocking(move||jobs::preview(&engine,&tool,&inputs,&options,&cache,operation.cancel.clone())).await?;
 expose_tool_image(&state,&mut value)?;Ok(value)
}
#[tauri::command]async fn print_document(state:State<'_,AppState>,id:String)->Result<(),String>{
 let d=doc(&state,&id)?;let operation=state.operations.begin(&id,None)?;
 #[cfg(windows)]let engine=state.engine.clone();
 #[cfg(target_os="macos")]let cache=state.cache.clone();
 blocking(move||{let snapshot=d.lock().snapshot(None)?;operation.check()?;
 #[cfg(target_os="macos")] {
  // Preview opens asynchronously. Keep its independent copy for this app session.
  let path=cache.join(format!("print-{}.pdf",uuid::Uuid::new_v4()));
  if std::fs::hard_link(&snapshot.path,&path).is_err(){std::fs::copy(&snapshot.path,&path).map_err(|_|"Cannot prepare print preview")?;}
  operation.check()?;
  let status=std::process::Command::new("/usr/bin/open").args(["-a","Preview"]).arg(&path).status().map_err(|_|"Could not open system print preview")?;
  if !status.success(){let _=std::fs::remove_file(path);return Err("Could not open system print preview".into())}
 }
 #[cfg(windows)]printing::print(&engine,&snapshot,&operation.cancel)?;
 Ok(())}).await
}
#[tauri::command]async fn prepare_tool_input(state:State<'_,AppState>,id:String,revision:Option<u64>)->Result<String,String>{
 let d=doc(&state,&id)?;
 let engine=state.engine.clone();
 let operation=state.operations.begin(&id,None)?;
 let (path,snapshot)=blocking(move||{
  let snapshot=d.lock().snapshot(revision)?;
  let mut path=snapshot.path.clone();
  // No rewriting or full duplicate of a large unencrypted document.
  if !snapshot.password.is_empty(){
   path.set_file_name("unlocked.pdf");
   engine.request(json!({"action":"unlock","input":snapshot.path,"password":snapshot.password,"output":path}),&operation.cancel)?;
  }
  operation.check()?;
  Ok((path.canonicalize().map_err(|_|"Missing tool input")?,snapshot))
 }).await?;
 let name=path.to_string_lossy().into_owned();
 state.tool_inputs.0.lock().insert(path,Arc::new(snapshot));
 Ok(name)
}
#[tauri::command]fn release_tool_input(state:State<AppState>,path:PathBuf){
 let lease=state.tool_inputs.0.lock().remove(&path);
 drop(lease);
}
#[tauri::command]fn lan_address()->String{std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s|{s.connect("192.168.0.1:9")?;s.local_addr()}).map(|a|a.ip().to_string()).unwrap_or_else(|_|"127.0.0.1".into())}
#[tauri::command]async fn collaboration_host(state:State<'_,AppState>,id:String,address:String)->Result<Value,String>{
 let original=doc(&state,&id)?;let engine=state.engine.clone();let cache=state.cache.clone();let bind:std::net::SocketAddr=format!("{address}:0").parse().map_err(|_|"Enter a local IPv4 address")?;
 let (session,host)=blocking(move||{let d=original.lock();if d.view.format!="pdf"{return Err("Office collaboration is not supported yet. Export a PDF copy to share.".into())}if std::fs::metadata(d.current()).map_err(|e|e.to_string())?.len()>2*1024*1024*1024{return Err("Shared document exceeds 2 GB".into())}let temp=tempfile::Builder::new().suffix(".pdf").tempfile_in(&cache).map_err(|e|e.to_string())?;engine.request(json!({"action":"unlock","input":d.current(),"password":d.password,"output":temp.path()}),&fresh_cancel())?;let mut s=Session::open(&engine,&cache,temp.path(),String::new())?;s.view.name=d.view.name.clone();let session=Arc::new(Mutex::new(s));let host=collaboration::Host::start(session.clone(),engine,bind)?;Ok((session,host))}).await?;
 session.lock().recovery=Some(state.recovery.clone());let view=session.lock().view.clone();let invitation=host.invitation.clone();state.operations.open(&view.id);state.docs.lock().insert(view.id.clone(),session);state.hosts.lock().insert(view.id.clone(),host);Ok(json!({"document":view,"invitation":invitation,"role":"host"}))
}
#[tauri::command]async fn collaboration_join(state:State<'_,AppState>,invitation:String)->Result<Value,String>{
 let engine=state.engine.clone();let cache=state.cache.clone();let recovery=state.recovery.clone();let (session,client)=blocking(move||{let mut client=collaboration::Client::new(&invitation)?;let snapshot=client.exchange(None,&cache)?.ok_or("Missing snapshot")?;let result=Session::open(&engine,&cache,&snapshot.path,String::new());let _=std::fs::remove_file(snapshot.path);let mut session=result?;session.view.name=snapshot.name;session.view.revision=snapshot.revision;client.accepted(snapshot.revision);client.resume_at(&recovery)?;Ok((session,client))}).await?;let mut session=session;session.recovery=Some(state.recovery.clone());let view=session.view.clone();state.operations.open(&view.id);state.docs.lock().insert(view.id.clone(),Arc::new(Mutex::new(session)));state.client_connections.lock().insert(view.id.clone(),client.connections.clone());state.clients.lock().insert(view.id.clone(),Arc::new(Mutex::new(client)));Ok(json!({"document":view,"role":"guest"}))
}
#[tauri::command]
async fn collaboration_sync(state:State<'_,AppState>,id:String,revision:Option<u64>)->Result<Option<SessionView>,String>{
 let document=doc(&state,&id)?;
 let client=state.clients.lock().get(&id).cloned();
 let engine=state.engine.clone();
 let cache=state.cache.clone();
 blocking(move||{
   if let Some(client)=client {
     let mut client=client.lock();
     if let Some(snapshot)=client.exchange(None,&cache)? {
       let result=documents::adopt_received(&document,&engine,&snapshot.path,snapshot.name,snapshot.revision,||client.connections.stopped());
       let _=std::fs::remove_file(snapshot.path);
       let view=result?;
       client.accepted(snapshot.revision);
       return Ok(Some(view))
     }
   }
   let session=document.lock();
   Ok((revision!=Some(session.view.revision)).then(||session.view.clone()))
 }).await
}
#[tauri::command]
async fn collaboration_draft(state:State<'_,AppState>,id:String)->Result<Value,String>{
 let client=state.clients.lock().get(&id).cloned().ok_or("Session ended")?;
 blocking(move||{
    let client=client.lock();
    Ok(json!({"text":client.draft_text(),"status":client.draft_status()}))
 }).await
}
#[tauri::command]fn collaboration_leave(state:State<AppState>,id:String){state.hosts.lock().remove(&id);if let Some(c)=state.client_connections.lock().remove(&id){c.close();}state.clients.lock().remove(&id);}
#[tauri::command]
async fn local_storage(state:State<'_,AppState>,clear_cache:bool)->Result<Value,String>{
 let docs:Vec<_>=state.docs.lock().values().cloned().collect();
 let root=state.recovery.clone();
 blocking(move||{
  let mut stats=typing::run(&root,"",&json!({"action":"stats"}))?;
  let mut bytes=0u64;
  for doc in docs {bytes+=doc.lock().cache_bytes(clear_cache)?;}
  stats["cacheBytes"]=json!(bytes);
  Ok(stats)
 }).await
}
#[tauri::command]
async fn typing_input(state:State<'_,AppState>,id:String,request:Value)->Result<Value,String>{
 let root=state.recovery.clone();
 let source=if request["action"]=="clear"{String::new()}else{
    if state.clients.lock().contains_key(&id)||state.hosts.lock().contains_key(&id){return Err("Private input".into())}
    let session=doc(&state,&id)?;let d=session.lock();
    if !d.password.is_empty(){return Err("Private input".into())}
    d.view.path.clone()
 };
 blocking(move||typing::run(&root,&source,&request)).await
}
#[tauri::command]fn recovery_list(state:State<AppState>)->Result<Vec<Value>,String>{
 let docs=state.docs.lock();
 Ok(recovery::list(&state.recovery)?.into_iter().filter(|v|!docs.contains_key(v["key"].as_str().unwrap_or("").split('.').next().unwrap_or(""))).collect())
}
#[tauri::command]fn recovery_remove(state:State<AppState>,key:String)->Result<(),String>{
 if state.docs.lock().contains_key(key.split('.').next().unwrap_or("")){return Err("Document open".into())}
 recovery::remove(&state.recovery,&key)
}
#[tauri::command]async fn recovery_export(state:State<'_,AppState>,key:String,output:PathBuf)->Result<(),String>{
 let source=recovery::file(&state.recovery,&key)?;
 if source.extension()!=output.extension(){return Err("Keep the original file extension".into())}
 blocking(move||{
 let mut stage=tempfile::NamedTempFile::new_in(output.parent().ok_or("Invalid folder")?).map_err(|e|e.to_string())?;
 let mut input=std::fs::File::open(source).map_err(|e|e.to_string())?;
 std::io::copy(&mut input,&mut stage).map_err(|e|e.to_string())?;
 stage.as_file().sync_all().map_err(|e|e.to_string())?;
 stage.persist_noclobber(output).map_err(|_|"Choose a new filename")?;
 Ok(())}).await
}
#[tauri::command]fn quit_application(app:tauri::AppHandle){app.exit(0);}
#[tauri::command]fn launch_files()->Vec<String>{std::env::args().skip(1).filter(|s|(s.to_lowercase().ends_with(".pdf")||office::supported(std::path::Path::new(s)))&&std::path::Path::new(s).is_file()).collect()}
fn main(){
 let app=tauri::Builder::default().register_asynchronous_uri_scheme_protocol("bpdf-image",|context,request,responder|{
  let images=context.app_handle().state::<AppState>().images.clone();
  tauri::async_runtime::spawn_blocking(move||{
   let data=if request.method()==tauri::http::Method::GET{images.read(request.uri().path().trim_start_matches('/'))}else{Err("Method not allowed".into())};
   let(status,bytes)=match data{Ok(bytes)=>(200,bytes),Err(_)=>(404,Vec::new())};
   responder.respond(tauri::http::Response::builder().status(status).header("Content-Type","image/png").header("Cache-Control","no-store").header("X-Content-Type-Options","nosniff").body(bytes).expect("Static image response"));
  });
 }).plugin(tauri_plugin_dialog::init()).plugin(tauri_plugin_opener::init()).setup(|app|{
  #[cfg(target_os="macos")] native_icon::install().map_err(std::io::Error::other)?;
  let resources=if cfg!(debug_assertions){PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources")}else{app.path().resource_dir()?.join("resources")};let engine=Engine::new(resources);let cache=app.path().app_cache_dir()?.join(uuid::Uuid::new_v4().to_string());documents::create_private_session_dir(&cache)?;
  let (tx,rx)=mpsc::channel::<Job>();let tasks:Arc<Mutex<Vec<Task>>>=Arc::new(Mutex::new(Vec::new()));let worker_tasks=tasks.clone();let worker_engine=engine.clone();let handle=app.handle().clone();
  std::thread::spawn(move||{for job in rx{
   if job.cancel.load(Ordering::Acquire){handle.state::<AppState>().cancels.lock().remove(&job.id);continue;}
   let last_update=Mutex::new(std::time::Instant::now()-std::time::Duration::from_secs(1));
   let update=|progress:f64,message:&str|{
    let mut last=last_update.lock();if last.elapsed()<std::time::Duration::from_millis(100){return}*last=std::time::Instant::now();
   let task={let mut tasks=worker_tasks.lock();tasks.iter_mut().find(|t|t.id==job.id).and_then(|t|{
     if job.cancel.load(Ordering::Acquire)||t.state=="cancelled"||(t.progress==progress&&t.message==message){return None}
     t.state="running".into();t.progress=progress;t.message=message.into();t.revision+=1;Some(t.clone())
    })};if let Some(task)=task{let _=handle.emit("task-updated",task);}
   };
   update(0.01,"Processing locally");
   let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||jobs::run_isolated(&worker_engine,&job.tool,&job.inputs,&job.output,&job.options,&job.cancel,&update))).unwrap_or_else(|_|Err("Task worker failed".into()));
   let sizes=if job.tool=="compress"&&job.inputs.len()==1{std::fs::metadata(&job.inputs[0]).ok().zip(std::fs::metadata(&job.output).ok()).filter(|(_,out)|out.is_file()).map(|(input,out)|(input.len(),out.len()))}else{None};
   if result.is_ok() && sizes.is_some(){
    let state=handle.state::<AppState>();
    if let Ok(files)=compression_images(&state,&job){
      let _=handle.emit("compression-images",json!({"id":job.id,"files":files}));
    }else{state.images.close(&format!("compare-{}",job.id));}
   }
   if let Ok((_,_,report))=&result{if !report.is_empty(){let _=handle.emit("conversion-review",json!({"id":job.id,"items":report}));}}
   let task={let mut tasks=worker_tasks.lock();tasks.iter_mut().find(|t|t.id==job.id).map(|t|{
    match result{Ok((outputs,warnings,_))=>{t.state="completed".into();t.progress=1.;t.message="Completed".into();t.outputs=outputs;t.warnings=warnings;if let Some((input,output))=sizes{t.input_bytes=Some(input);t.output_bytes=Some(output);}},Err(e)=>{t.state=if e=="CANCELLED"{"cancelled"}else{"failed"}.into();t.message=e;}}
    t.revision+=1;t.clone()
   })};if let Some(task)=task{let _=handle.emit("task-updated",task);}
   handle.state::<AppState>().cancels.lock().remove(&job.id);
  }});
  let operations=operations::Operations::default();operations.open("tools");
  app.manage(AppState{recovery:app.path().app_local_data_dir()?.join("recovery"),tool_inputs:Default::default(),scheduler:scheduler::Scheduler::default(),images:Default::default(),client_connections:Default::default(),operations,hosts:Mutex::new(HashMap::new()),clients:Mutex::new(HashMap::new()),engine,cache,docs:Mutex::new(HashMap::new()),tasks,cancels:Mutex::new(HashMap::new()),queue:tx});Ok(())
 }).on_menu_event(|app,event|{
  if event.id().as_ref()=="quit"{if let Some(window)=app.get_webview_window("main"){let _=window.close();}}
  else{let _=app.emit("menu-action",event.id().as_ref());}
 }).invoke_handler(tauri::generate_handler![local_storage,typing_input,recovery_list,recovery_remove,recovery_export,native_menu::update_native_menu,cancel_request,office_content,edit_office,open_document,close_document,render_page,page_data,search_document,preview_edit,edit_document,document_history,save_document,save_original_document,list_tasks,clear_task_history,cancel_task,capabilities,submit_task,watermark_suggestions,watermark_candidates,preview_task,print_document,prepare_tool_input,release_tool_input,launch_files,quit_application,lan_address,collaboration_host,collaboration_join,collaboration_sync,collaboration_draft,collaboration_leave]).build(tauri::generate_context!()).expect("Failed to start BPDF");
 app.run(|handle,event|{match event{
  tauri::RunEvent::Exit=>{let state=handle.state::<AppState>();state.operations.shutdown();for c in state.cancels.lock().values(){c.store(true,Ordering::Relaxed);}state.hosts.lock().clear();for c in state.client_connections.lock().values(){c.close();}state.client_connections.lock().clear();state.clients.lock().clear();state.docs.lock().clear();let _=std::fs::remove_dir_all(&state.cache);},
  #[cfg(target_os="macos")] tauri::RunEvent::Opened{urls}=>{let files:Vec<_>=urls.into_iter().filter_map(|u|u.to_file_path().ok()).map(|p|p.to_string_lossy().to_string()).collect();let _=handle.emit("open-files",files);},_=>{}
 }});
}

#[cfg(test)]
mod tool_input_tests {
 use super::*;
 #[test]
 fn clearing_history_keeps_live_and_unseen_jobs_and_never_removes_files(){
  let dir=tempfile::tempdir().unwrap();
  let output=dir.path().join("结果.pdf");
  std::fs::write(&output,b"saved").unwrap();
  let mut tasks:Vec<Task>=["queued","running","completed","failed","cancelled","completed"].iter().enumerate().map(|(i,state)|Task{
   id:i.to_string(),tool:"merge".into(),revision:1,state:state.to_string(),input_bytes:None,output_bytes:None,
   progress:0.,message:String::new(),warnings:vec![],outputs:vec![output.to_string_lossy().into_owned()]
  }).collect();
  let ids:Vec<_>=(0..5).map(|n|n.to_string()).collect();
  remove_history(&mut tasks,&ids);
  remove_history(&mut tasks,&ids);
  assert_eq!(tasks.iter().map(|t|t.id.as_str()).collect::<Vec<_>>(),["0","1","5"]);
  assert_eq!(std::fs::read(output).unwrap(),b"saved");
 }
 #[test]
 #[ignore = "requires a bundled engine and the isolated worker"]
 fn queued_tool_keeps_reader_revision_until_export_finishes() {
  let cache=tempfile::tempdir().unwrap();
  let engine=Engine::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources"));
  let source=cache.path().join("中文.输入.pdf");
  let cancel=fresh_cancel();
  engine.request(json!({"action":"fixture","output":source,"pages":3}),&cancel).unwrap();
  let original=std::fs::read(&source).unwrap();
  let session=Session::open(&engine,cache.path(),&source,String::new()).unwrap();
  let snapshot=session.snapshot(Some(session.view.revision)).unwrap();
  let path=snapshot.path.canonicalize().unwrap();
  let inputs=ToolInputs::default();
  inputs.0.lock().insert(path.clone(),Arc::new(snapshot));
  let pins=inputs.retain(std::slice::from_ref(&path));
  drop(session);
  inputs.0.lock().remove(&path);
  assert_eq!(std::fs::read(&path).unwrap(),original);
  let output=cache.path().join("中文.提取.pdf");
  jobs::run_isolated(&engine,"extract",std::slice::from_ref(&path),&output,&json!({"pages":"3,1"}),&cancel,&|_,_|{}).unwrap();
  assert_eq!(engine.info(&output,"").unwrap()["pages"],2);
  drop(pins);
  assert!(!path.exists());
  assert_eq!(std::fs::read(&source).unwrap(),original);
 }
}
