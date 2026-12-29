#[path="ocr.rs"] mod ocr;
use crate::{engine::{Engine,Cancel,cancelled,selected_pages},export};
use serde::{Serialize,Deserialize};
use serde_json::{Value,json};
use std::{fs,path::{Path,PathBuf}};
use tempfile::TempDir;
#[derive(Clone,Serialize,Deserialize)]
pub struct Task{#[serde(default)]pub revision:u64,#[serde(rename="inputBytes",skip_serializing_if="Option::is_none")]pub input_bytes:Option<u64>,#[serde(rename="outputBytes",skip_serializing_if="Option::is_none")]pub output_bytes:Option<u64>,pub id:String,pub tool:String,pub state:String,pub progress:f64,pub message:String,pub outputs:Vec<String>,pub warnings:Vec<String>}
pub const TOOLS:&[&str]=&["merge","split","rotate","delete","extract","reorder","blank_page","page_numbers","clear_reviews","resize","crop","to_docx","to_pptx","to_xlsx","to_images","to_pdfa","to_txt","to_md","to_epub","word_pdf","ppt_pdf","excel_pdf","images_pdf","epub_pdf","caj_pdf","file_pdf","compress","repair","ocr","grayscale","watermark","remove_watermark","protect","unlock","rasterize","flatten","file_images"];
fn ext(p:&Path)->String{p.extension().unwrap_or_default().to_string_lossy().to_lowercase()}
fn str_opt<'a>(v:&'a Value,k:&str,default:&'a str)->&'a str{v[k].as_str().unwrap_or(default)}
// Cap continuous-tone image resolution. Never rasterize text or upscale images.
fn compression_dpi(name:&str)->Option<u32>{
 match name{
  "lossless"=>Some(0),"light"=>Some(450),"fine"=>Some(360),"print"=>Some(300),
  "standard"=>Some(240),"balanced"=>Some(150),"compact"=>Some(110),"screen"=>Some(72),
  _=>None
 }
}
pub fn validate(tool:&str,inputs:&[PathBuf],options:&Value)->Result<(),String>{
 if !TOOLS.contains(&tool){return Err("Unknown tool".into())}if inputs.is_empty(){return Err("Choose at least one file".into())}if inputs.len()>20000{return Err("Too many input files".into())}
 let formats:&[&str]=match tool{"ocr"=>&["pdf","png","jpg","jpeg"],"word_pdf"=>&["doc","docx"],"ppt_pdf"=>&["ppt","pptx"],"excel_pdf"=>&["xls","xlsx"],"images_pdf"=>&["png","jpg","jpeg","tif","tiff","bmp","webp"],"epub_pdf"=>&["epub"],"caj_pdf"=>&["caj","nh"],"file_pdf"|"file_images"=>&["pdf","doc","docx","ppt","pptx","xls","xlsx","png","jpg","jpeg","tif","tiff","bmp","webp","txt","md","html","htm","epub","caj","nh"],_=>&["pdf"]};
 for p in inputs{if !p.is_file(){return Err("An input file is missing".into())}if !formats.contains(&ext(p).as_str()){return Err(format!("Unsupported input format for {tool}: {}",ext(p)))}}
 if tool=="merge"&&inputs.len()<2{return Err("Choose at least two PDF files".into())}
 if tool=="delete"&&matches!(str_opt(options,"pages","").trim(),""|"all"){return Err("Select at least one page".into())}
 if tool=="blank_page" && !matches!(str_opt(options,"pages","").parse::<usize>(),Ok(1..=19999)){
  return Err("Choose one page for insertion".into())
 }
 if tool=="protect"{
  let password=str_opt(options,"newPassword","");
  if password.is_empty(){return Err("Password required".into())}
  // The encryption engine truncates at 127 UTF-8 bytes. Do not silently
  // accept a password whose suffix cannot be authenticated.
  if password.len()>127{return Err("New password exceeds 127 UTF-8 bytes".into())}
  if password.contains('\0'){return Err("Password must not contain NUL".into())}
  if password.contains([',','\r','\n']){return Err("Password must not contain commas or line breaks".into())}
 }
 let numeric=|key:&str,min:f64,max:f64|->Result<(),String>{if let Some(value)=options.get(key){let n=value.as_f64().ok_or_else(||format!("Invalid {key}"))?;if !n.is_finite()||n<min||n>max{return Err(format!("{key} must be between {min} and {max}"))}}Ok(())};
 if ["ocr","to_images","file_images","rasterize","grayscale"].contains(&tool){numeric("dpi",if tool=="ocr"{72.}else{36.},if tool=="ocr"{288.}else{600.})?;}
 if tool=="split"{numeric("chunk",1.,20000.)?;if options.get("chunk").is_some()&&options["chunk"].as_u64().is_none(){return Err("Pages per file must be an integer".into())}}
 if tool=="resize"{numeric("width",36.,14400.)?;numeric("height",36.,14400.)?;}
 if tool=="crop"{for key in ["left","top","right","bottom"]{numeric(key,0.,10000.)?;}}
 if tool=="rotate"{numeric("angle",-360.,360.)?;if options.get("angle").is_some()&&options["angle"].as_f64().unwrap()%90.!=0.{return Err("Rotation must be a multiple of 90".into())}}
 if tool=="watermark"{
  if str_opt(options,"text","").trim().is_empty(){return Err("Enter watermark text".into())}
  numeric("size",4.,200.)?;numeric("opacity",0.,1.)?;
  if options["opacity"].as_f64()==Some(0.){return Err("Watermark opacity must be positive".into())}
 }
 if tool=="compress"&&compression_dpi(str_opt(options,"quality","balanced")).is_none(){return Err("Invalid compression preset".into())}
 if tool=="grayscale"&&! ["gray","mono"].contains(&str_opt(options,"colorMode","gray")){return Err("Invalid color mode".into())}
 Ok(())
}
fn export_images(engine:&Engine,input:&Path,output:&Path,options:&Value,cancel:&Cancel,progress:&dyn Fn(f64,&str))->Result<(),String>{
 let password=str_opt(options,"password","");let count=engine.request(json!({"action":"page_count","input":input,"password":password}),cancel)?["pages"].as_u64().ok_or("Invalid page count")?as usize;
 let selected=selected_pages(str_opt(options,"pages",""),count,true)?;fs::create_dir_all(output).map_err(|e|e.to_string())?;
 // Preserve traditional filenames for ascending selections. For sequences
 // such as 3,1,1, include the output index so repeated pages never collide.
 let ordered=selected.windows(2).any(|pair|pair[0]>=pair[1]);
 for (index,page) in selected.iter().enumerate(){
  cancelled(cancel)?;
  let mut per=options.clone();per["pages"]=json!((page+1).to_string());
  engine.request(json!({"action":"to_images","input":input,"password":password,"output":output,"options":per}),cancel)?;
  let name=format!("page-{:05}.png",page+1);
  let source=output.join(&name);
  if !fs::metadata(&source).is_ok_and(|m|m.is_file()&&m.len()>0){return Err("Missing page image".into())}
  if ordered{fs::rename(&source,output.join(format!("{:05}-{name}",index+1))).map_err(|e|e.to_string())?;}
  progress((index+1)as f64/selected.len()as f64,"Exporting page images");
 }
 Ok(())
}
fn office(engine:&Engine,input:&Path,output:&Path,temp:&Path,cancel:&Cancel)->Result<(),String>{office_convert(engine,input,output,temp,"pdf",cancel)}
pub fn office_convert(engine:&Engine,input:&Path,output:&Path,temp:&Path,format:&str,cancel:&Cancel)->Result<(),String>{
 static OFFICE_LOCK:std::sync::Mutex<()>=std::sync::Mutex::new(());
 let _guard=loop{crate::engine::cancelled(cancel)?;match OFFICE_LOCK.try_lock(){Ok(g)=>break g,Err(std::sync::TryLockError::WouldBlock)=>std::thread::sleep(std::time::Duration::from_millis(40)),Err(_)=>return Err("Office worker unavailable".into())}};
 if !["pdf","docx","xlsx","pptx"].contains(&format){return Err("Unsupported Office output".into())}
 #[cfg(windows)]
 return retry_office_start(cancel,||office_attempt(engine,input,output,temp,format,cancel));
 #[cfg(not(windows))]
 office_attempt(engine,input,output,temp,format,cancel)
}

// One fresh process and profile only for a stalled initialization. Never
// replay loads, edits, exports, cancellations or permission errors.
#[cfg(any(windows,test))]
fn retry_office_start(cancel:&Cancel,mut attempt:impl FnMut()->Result<(),String>)->Result<(),String>{
 cancelled(cancel)?;
 match attempt(){
  Err(error) if error=="Office timeout during initialize"=>{
   cancelled(cancel)?;
   attempt()
  }
  other=>other,
 }
}
#[cfg(test)]
#[test]
fn office_retry_is_limited_to_initialization(){
 use std::sync::atomic::Ordering;
 let stop=crate::engine::fresh_cancel();
 let mut calls=0;
 let result=retry_office_start(&stop,||{
  calls+=1;
  if calls==1{Err("Office timeout during initialize".into())}else{Ok(())}
 });
 assert!(result.is_ok());assert_eq!(calls,2);
 for (reason,n) in [("Office timeout during initialize",2),("Office timeout during load",1),("Office timeout during export",1),("CANCELLED",1),("Permission denied",1)]{
  let mut runs=0;
  assert!(retry_office_start(&stop,||{runs+=1;Err(reason.into())}).is_err());
  assert_eq!(runs,n);
 }
 let mut runs=0;
 let err=retry_office_start(&stop,||{runs+=1;stop.store(true,Ordering::Release);Err("Office timeout during initialize".into())}).unwrap_err();
 assert_eq!(err,"CANCELLED");assert_eq!(runs,1);
}
// Build the full profile under the worker's own scratch directory. Existing
// children of a host-created directory may retain a higher integrity label.
#[cfg_attr(windows,allow(dead_code))]
pub(crate) fn office_profile(temp:&Path)->Result<PathBuf,String>{
 let profile=temp.join(format!("office-profile-{}",uuid::Uuid::new_v4()));fs::create_dir_all(profile.join("user")).map_err(|e|e.to_string())?;
 // Never activate macros, external links or document JavaScript.
 let policy=r#"<?xml version="1.0"?><oor:items xmlns:oor="http://openoffice.org/2001/registry"><item oor:path="/org.openoffice.Office.Common/Security/Scripting"><prop oor:name="MacroSecurityLevel" oor:op="fuse"><value>3</value></prop><prop oor:name="DisableMacrosExecution" oor:op="fuse"><value>true</value></prop></item><item oor:path="/org.openoffice.Office.Common/Misc"><prop oor:name="UseSystemFileDialog" oor:op="fuse"><value>false</value></prop></item>"#;
 let mut settings=policy.to_owned();
 #[cfg(windows)]
 {
  // Conversion profiles do not need interactive windows. In particular,
  // avoid the Calc name box on Windows (tdf#174142). Never change the
  // user's LibreOffice profile or document view settings.
  settings.push_str(r#"<item oor:path="/org.openoffice.Office.Views/Windows">"#);
  for key in ["26100","scalc/26100","scalc/10336","simpress/10336","sdraw/10336",
              "27414","simpress/27414","27415","sdraw/27415"]{
   settings.push_str(&format!(r#"<node oor:name="{key}" oor:op="replace"><prop oor:name="Visible" oor:type="xs:boolean" xmlns:xs="http://www.w3.org/2001/XMLSchema"><value>false</value></prop></node>"#));
  }
  settings.push_str("</item>");
  // Do not construct the slide pane (SID_LEFT_PANE_IMPRESS) or
  // interactive toolbar controls in a headless import profile.
  settings.push_str(r#"<item oor:path="/org.openoffice.Office.UI.ImpressWindowState/UIElements/States">"#);
  for bar in ["toolbar","standardbar","textobjectbar","drawingobjectbar","commontaskbar"]{
   settings.push_str(&format!(r#"<node oor:name="private:resource/toolbar/{bar}" oor:op="fuse"><prop oor:name="Visible" oor:type="xs:boolean" xmlns:xs="http://www.w3.org/2001/XMLSchema" oor:op="fuse"><value>false</value></prop></node>"#));
  }
  settings.push_str("</item>");
 }
 settings.push_str("</oor:items>");
 fs::write(profile.join("user/registrymodifications.xcu"),settings).map_err(|e|e.to_string())?;
 Ok(profile)
}
fn office_attempt(engine:&Engine,input:&Path,output:&Path,temp:&Path,format:&str,cancel:&Cancel)->Result<(),String>{
 let dir=temp.join(format!("office-output-{}",uuid::Uuid::new_v4()));fs::create_dir(&dir).map_err(|e|e.to_string())?;
 let result=dir.join(input.file_name().ok_or("Missing Office filename")?).with_extension(format);
 #[cfg(windows)]
 {
  engine.worker(json!({"mode":"office_convert","input":input,"output":result,"format":format}),&[input],&[&dir],cancel)?;
  validate_output_tree(&result,0)?;
 }
 #[cfg(not(windows))]
 {
 let profile=office_profile(temp)?;
 let mut cmd=engine.command("soffice",&[input,temp],&[temp])?;let url=tauri::Url::from_directory_path(&profile).map_err(|_|"Invalid Office profile path")?.to_string();cmd.arg(format!("-env:UserInstallation={url}")).args(["--headless","--nologo","--nodefault","--nolockcheck","--norestore","--convert-to",format,"--outdir"]).arg(&dir).arg(input);
 engine.execute(cmd,cancel,300)?;
 }
 if !result.exists(){return Err("Office conversion produced no output".into())}fs::copy(result,output).map_err(|e|e.to_string())?;Ok(())
}
// Called only by the isolated parser. Decode once to a private lossless
// intermediate so all MuPDF paths see the same colour and alpha channels.
pub fn webp_to_png(input:&Path,output:&Path)->Result<(),String>{
 use std::io::{BufReader,BufWriter};
 let file=fs::File::open(input).map_err(|_|"Cannot read WebP image")?;
 if file.metadata().map_err(|_|"Missing WebP image")?.len()>128*1024*1024{return Err("WebP input exceeds 128 MiB".into())}
 let mut decoder=image_webp::WebPDecoder::new(BufReader::new(file)).map_err(|_|"Invalid WebP image")?;
 decoder.set_memory_limit(256*1024*1024);
 let (width,height)=decoder.dimensions();
 if width==0||height==0||u64::from(width)*u64::from(height)>40_000_000{return Err("WebP image exceeds render memory limit".into())}
 if decoder.is_animated(){return Err("Animated WebP requires a still image".into())}
 let mut pixels=Vec::new();
 let size=decoder.output_buffer_size().ok_or("Invalid WebP dimensions")?;
 pixels.try_reserve_exact(size).map_err(|_|"Insufficient memory for WebP image")?;
 pixels.resize(size,0);
 decoder.read_image(&mut pixels).map_err(|_|"Cannot decode WebP image")?;
 let color=if decoder.has_alpha(){png::ColorType::Rgba}else{png::ColorType::Rgb};
 drop(decoder);
 let file=fs::OpenOptions::new().write(true).create_new(true).open(output).map_err(|_|"Cannot stage WebP image")?;
 let mut encoder=png::Encoder::new(BufWriter::new(file),width,height);
 encoder.set_color(color);
 encoder.set_depth(png::BitDepth::Eight);
 encoder.set_compression(png::Compression::Fastest);
 let mut writer=encoder.write_header().map_err(|_|"Cannot write image header")?;
 writer.write_image_data(&pixels).and_then(|_|writer.finish()).map_err(|_|"Cannot save decoded image".into())
}
fn convert_pdf(engine:&Engine,input:&Path,output:&Path,temp:&Path,options:&Value,cancel:&Cancel)->Result<Vec<String>,String>{
 let suffix=ext(input);match suffix.as_str(){
 "pdf"=>{engine.request(json!({"action":"unlock","input":input,"password":str_opt(options,"password",""),"output":output}),cancel)?;},
 "doc"|"docx"|"ppt"|"pptx"|"xls"|"xlsx"=>{office(engine,input,output,temp,cancel)?;let mut notes=crate::export::office_review(input);notes.push("Office pagination depends on available fonts. Review font substitutions and spreadsheet print areas.".into());return Ok(notes);},
 "webp"=>{
  let image=temp.join("decoded-webp.png");
  webp_to_png(input,&image)?;
  engine.request(json!({"action":"convert","input":image,"output":output}),cancel)?;
 },
 "png"|"jpg"|"jpeg"|"bmp"|"tif"|"tiff"=>{engine.request(json!({"action":"convert","input":input,"output":output}),cancel)?;},
 "epub"=>{engine.request(json!({"action":"convert","input":input,"output":output}),cancel)?;},
 "html"|"htm"=>{engine.request(json!({"action":"convert","input":input,"output":output,"resourceRoot":input.parent().ok_or("Missing HTML resource directory")?}),cancel)?;},
 "txt"|"md"=>{
  let text=fs::read_to_string(input).map_err(|_|"Text input must use UTF-8 encoding")?;
  let html=if suffix=="txt"{format!("<html><head><meta charset='UTF-8'></head><body><pre>{}</pre></body></html>",text.replace('&',"&amp;").replace('<',"&lt;").replace('>',"&gt;"))}else if suffix=="md"{let mut body=String::new();pulldown_cmark::html::push_html(&mut body,pulldown_cmark::Parser::new(&text));format!("<html><head><meta charset='UTF-8'></head><body>{body}</body></html>")}else{text};
  // MuPDF's HTML renderer has no networking or JavaScript execution.
  let local=temp.join(format!("text-{}.html",uuid::Uuid::new_v4()));fs::write(&local,html).map_err(|e|e.to_string())?;engine.request(json!({"action":"convert","input":local,"output":output}),cancel)?;
 },
 "caj"|"nh"=>{crate::caj::convert(engine,input,output,temp,cancel)?;},
 _=>return Err(format!("Unsupported input format: {suffix}"))
 }
 let _=options;Ok(if matches!(suffix.as_str(),"docx"|"xlsx"|"pptx"){crate::export::office_review(input)}else{vec![]})
}
fn gs(engine:&Engine,input:&Path,output:&Path,args:&[String],cancel:&Cancel)->Result<(),String>{let mut cmd=engine.command("gs",&[input],&[output])?;cmd.args(["-dSAFER","-dBATCH","-dNOPAUSE","-dQUIET","-sDEVICE=pdfwrite"]).args(args).arg(format!("-sOutputFile={}",output.display())).arg(input);engine.execute(cmd,cancel,900)?;Ok(())}
// Keep page annotations and reconcile AcroForm fields (including name
// collisions). Grafting individual pages loses both. Also used for OCR.
fn merge_page_files(engine:&Engine,pages:&[PathBuf],range:&str,output:&Path,temp:&Path,cancel:&Cancel)->Result<(),String>{
 let ranges=pages.iter().map(|p|json!({"file":p,"range":range})).collect();
 merge_page_ranges(engine,ranges,output,temp,cancel)
}
fn merge_page_ranges(engine:&Engine,ranges:Vec<Value>,output:&Path,temp:&Path,cancel:&Cancel)->Result<(),String>{
 cancelled(cancel)?;let config=temp.join("page-merge.json");
 let job=json!({"empty":"","outputFile":output,"keepFilesOpen":"n","pages":ranges});
 fs::write(&config,serde_json::to_vec(&job).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
 let mut cmd=engine.command("qpdf",&[temp],&[output])?;cmd.arg(format!("--job-json-file={}",config.display()));engine.execute(cmd,cancel,900)?;Ok(())
}
// Keep the original encryption dictionary, including owner permissions. Only
// compare sizes after re-encryption. Neither password appears in process args.
fn protect_trial(engine:&Engine,source:&Path,trial:&Path,password:&str,cancel:&Cancel)->Result<PathBuf,String>{
 let dest=trial.with_extension("protected.pdf");
 let mut config=tempfile::NamedTempFile::new().map_err(|_|"Cannot stage protection")?;
 serde_json::to_writer(config.as_file_mut(),&json!({
    "inputFile":trial,"outputFile":dest,"copyEncryption":source,"encryptionFilePassword":password
 })).map_err(|_|"Cannot stage protection")?;
 let mut command=engine.command("qpdf",&[source,trial,config.path()],&[&dest])?;
 command.arg(format!("--job-json-file={}",config.path().display()));
 if engine.execute(command,cancel,600).is_err(){
    cancelled(cancel)?;
    return Err("Cannot preserve PDF protection. The original file was kept.".into())
 }
 drop(config);
 fs::remove_file(trial).map_err(|_|"Cannot clear trial")?;
 Ok(dest)
}
fn one(report:&mut Vec<Value>,engine:&Engine,tool:&str,inputs:&[PathBuf],output:&Path,temp:&Path,options:&Value,cancel:&Cancel,progress:&dyn Fn(f64,&str))->Result<Vec<String>,String>{
 cancelled(cancel)?;let input=&inputs[0];let password=str_opt(options,"password","");let mut warnings=Vec::new();
 match tool{
 "blank_page"|"page_numbers"|"clear_reviews"=>{
  let before=engine.request(json!({"action":"page_count","input":input,"password":password}),cancel)?["pages"].as_u64().ok_or("Missing page count")?;
  let expected=before+u64::from(tool=="blank_page");
  if expected>20000{return Err("Too many pages".into())}
  engine.request(json!({"action":tool,"input":input,"password":password,"output":output,"options":options}),cancel)?;
  let after=engine.request(json!({"action":"page_count","input":output,"password":password}),cancel)?;
  if after["pages"].as_u64()!=Some(expected){return Err("Output page count mismatch".into())}
  return Ok(warnings)
 }
 "merge"|"extract"|"reorder" if tool=="merge"||str_opt(options,"pages","").contains(',')=>{
  let count=engine.request(json!({"action":"page_count","inputs":inputs,"password":password}),cancel)?["pages"].as_u64().ok_or("Invalid page count")?;
  // MuPDF rearranges references. When the same page occurs twice,
  // editing one copy would also change the other. Build separate pages
  // and fields for repeated selections. Keep ordinary moves in-place.
  let (range,expected)=if tool=="merge"{("1-z".to_owned(),count)}else{
   let selected=selected_pages(str_opt(options,"pages",""),count as usize,true)?;
   let mut seen=std::collections::HashSet::new();
   if selected.iter().all(|n|seen.insert(*n)){
    engine.request(json!({"action":tool,"inputs":inputs,"password":password,"output":output,"options":options}),cancel)?;
    engine.request(json!({"action":"info","input":output}),cancel)?;
    return Ok(warnings)
   }
   (selected.iter().map(|n|(n+1).to_string()).collect::<Vec<_>>().join(","),selected.len()as u64)
  };
  let scratch=tempfile::tempdir_in(temp).map_err(|_|"Cannot stage PDF merge")?;
  let mut sources=inputs.to_vec();
  // Keep credentials out of command lines and the qpdf job description.
  if !password.is_empty(){
   for (index,path) in sources.iter_mut().enumerate(){
    cancelled(cancel)?;
    let plain=scratch.path().join(format!("{index}.pdf"));
    engine.request(json!({"action":"unlock","input":&*path,"password":password,"output":plain}),cancel)?;
    *path=plain;
   }
  }
  progress(0.2,"Preparing PDF");
  let joined=scratch.path().join("joined.pdf");
  merge_page_files(engine,&sources,&range,&joined,scratch.path(),cancel)?;
  progress(0.8,"Checking output");
  // Use the normal save path to strip PDF actions before publication.
  engine.request(json!({"action":"repair","input":joined,"output":output}),cancel)?;
  if engine.request(json!({"action":"info","input":output}),cancel)?["pages"].as_u64()!=Some(expected){return Err("Merged document page count changed".into())}
  return Ok(warnings)
 },
 "images_pdf"=>{
  let mut images=Vec::with_capacity(inputs.len());
  for (index,path) in inputs.iter().enumerate(){
   cancelled(cancel)?;
   match ext(path).as_str(){
    "webp"=>{let png=temp.join(format!("image-{index}.png"));webp_to_png(path,&png)?;images.push(png);}
    "tif"|"tiff"=>{
     // The single-image constructor silently drops all but the first TIFF
     // frame. The document reader walks all IFDs, preserving their order.
     let pdf=temp.join(format!("image-{index}.pdf"));
     engine.request(json!({"action":"convert","input":path,"output":pdf}),cancel)?;
     images.push(pdf);
    }
    _=>images.push(path.clone())
   }
  }
  engine.request(json!({"action":"images_pdf","inputs":images,"output":output}),cancel)?;
 },
 "word_pdf"|"ppt_pdf"|"excel_pdf"|"epub_pdf"|"caj_pdf"|"file_pdf"=>{warnings.extend(convert_pdf(engine,input,output,temp,options,cancel)?);},
 "to_docx"|"to_pptx"|"to_xlsx"|"to_md"|"to_txt"|"to_epub"=>{
    let assets=temp.join("assets");
    fs::create_dir_all(&assets).map_err(|e|e.to_string())?;
    let models=export::scan::models(str_opt(options,"language","auto"))?;
    let mut request=json!({"action":"layout","input":input,"password":password,"formAppearance":true});
    if !matches!(tool,"to_txt"|"to_xlsx"){request["assetDir"]=json!(assets);}
    let mut layout=engine.request(request,cancel)?;
    let pages=layout["pages"].as_array_mut().ok_or("Invalid page layout")?;
    ocr::editable(engine,input,password,temp,models,pages,cancel,progress)?;
    progress(0.85,"Rebuilding editable content");cancelled(cancel)?;
    warnings.extend(export::export_checked(&layout,tool,output,report)?);
 },
 "split"=>{fs::create_dir_all(output).map_err(|e|e.to_string())?;let count=engine.request(json!({"action":"page_count","input":input,"password":password}),cancel)?["pages"].as_u64().ok_or("Invalid page count")? as usize;let chunk=options["chunk"].as_u64().unwrap_or(1)as usize;if chunk==0{return Err("Pages per file must be positive".into())}for start in (0..count).step_by(chunk){cancelled(cancel)?;let end=(start+chunk).min(count);let dest=output.join(format!("pages-{:05}-{:05}.pdf",start+1,end));engine.request(json!({"action":"extract","input":input,"password":password,"output":dest,"options":{"pages":format!("{}-{}",start+1,end)}}),cancel)?;progress(end as f64/count as f64,"Splitting pages");}},
 "to_images"=>{export_images(engine,input,output,options,cancel,progress)?;},
 "file_images"=>{let converted=temp.join("converted.pdf");warnings.extend(convert_pdf(engine,input,&converted,temp,options,cancel)?);export_images(engine,&converted,output,options,cancel,progress)?;},
 "ocr"=>{
  // Keep decoding inside the isolated image worker. Limit the intermediate
  // page size exactly as Images to PDF does, even for high-resolution photos.
  let converted = temp.join("ocr-source.pdf");
  let (input, password) = if ext(input) == "pdf" {
      (input, password)
  } else {
      engine.request(json!({"action":"images_pdf","inputs":[input],"output":converted}),cancel)?;
      (&converted, "")
  };
  let orientation_uncertain=ocr::searchable(engine,input,password,output,temp,options,cancel,progress)?;
  if orientation_uncertain{warnings.push("Orientation could not be determined confidently on some pages; their original direction was preserved. Review those pages.".into());}
  warnings.push("Eligible text pages are preserved. Review recognized pages and save the original for interactive forms.".into());
 },
 "to_pdfa"=>{let decrypted=temp.join("input.pdf");engine.request(json!({"action":"unlock","input":input,"password":password,"output":decrypted}),cancel)?;
  let icc=engine.resources.join("runtime/ghostscript/iccprofiles/srgb.icc");if !icc.exists(){return Err("Missing bundled PDF/A color profile".into())}let profile=temp.join("PDFA.ps");let iccstr=icc.to_string_lossy().replace('\\',"\\\\").replace('(',"\\(").replace(')',"\\)");
  fs::write(&profile,format!("/ICCProfile ({iccstr}) def\n[/_objdef {{icc_PDFA}} /type /stream /OBJ pdfmark\n[{{icc_PDFA}} << /N 3 >> /PUT pdfmark\n[{{icc_PDFA}} ICCProfile (r) file /PUT pdfmark\n[/_objdef {{OutputIntent_PDFA}} /type /dict /OBJ pdfmark\n[{{OutputIntent_PDFA}} << /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile {{icc_PDFA}} /OutputConditionIdentifier (sRGB) >> /PUT pdfmark\n[{{Catalog}} << /OutputIntents [{{OutputIntent_PDFA}}] >> /PUT pdfmark\n")).map_err(|e|e.to_string())?;
  let mut cmd=engine.command("gs",&[&profile,&decrypted],&[output])?;cmd.args(["-dSAFER","-dBATCH","-dNOPAUSE","-dQUIET","-sDEVICE=pdfwrite","-dPDFA=2","-dPDFACompatibilityPolicy=2","-sColorConversionStrategy=RGB"]).arg(format!("--permit-file-read={}",icc.display())).arg(format!("-sOutputFile={}",output.display())).arg(profile).arg(decrypted);engine.execute(cmd,cancel,900)?;warnings.push("PDF/A-2b output generated. Independent veraPDF validation is required for archival certification.".into());
 },
 "compress"=>{
  progress(0.05,"Preparing PDF");
  let source=engine.request(json!({"action":"page_count","input":input,"password":password,"checkEncryption":true}),cancel)?;
  let encrypted=source["encrypted"].as_bool().ok_or("Could not verify PDF protection")?;
  // Decrypted scratch data belongs to the worker directory, never the user-selected folder.
  let private=tempfile::tempdir().map_err(|_|"No private compression storage")?;
  let temp=private.path();
  let quality=str_opt(options,"quality","balanced");let unlocked=temp.join("unlocked.pdf");engine.request(json!({"action":"unlock","input":input,"password":password,"output":unlocked}),cancel)?;
  let target=options["targetBytes"].as_u64().unwrap_or(0);
  let levels=["lossless","standard","balanced","compact","screen"];
  let allowed=levels.iter().position(|q|*q==quality);
  let attempts:Vec<&str>=if target>0 && allowed.is_some(){levels[..=allowed.unwrap()].to_vec()}else{vec![quality]};
  let mut best=input.to_path_buf();
  let mut bytes=fs::metadata(&best).map_err(|_|"Input unavailable")?.len();
  let mut lossy=false;
  for (i,&level) in attempts.iter().enumerate(){
   cancelled(cancel)?;
   if bytes<=target{break}
   progress(0.15+0.75*i as f64/attempts.len() as f64,"Compressing PDF");
   let trial=temp.join(format!("compression-{i}.pdf"));
   if level=="lossless"{
    let mut cmd=engine.command("qpdf",&[&unlocked],&[&trial])?;
    cmd.args(["--object-streams=generate","--recompress-flate","--compression-level=9"]).arg(&unlocked).arg(&trial);
    engine.execute(cmd,cancel,600)?;
   }else{
    let dpi=compression_dpi(level).ok_or("Invalid compression preset")?;
    let preset=if dpi>=240{"/printer"}else if dpi>=110{"/ebook"}else{"/screen"};
    let mut args=vec![format!("-dPDFSETTINGS={preset}")];
    for kind in ["Color","Gray"]{
     args.extend([format!("-dDownsample{kind}Images=true"),format!("-d{kind}ImageResolution={dpi}"),format!("-d{kind}ImageDownsampleThreshold=1.0"),format!("-d{kind}ImageDownsampleType=/Bicubic")]);
    }
    gs(engine,&unlocked,&trial,&args,cancel)?;
   }
   let trial=if encrypted{protect_trial(engine,input,&trial,password,cancel)?}else{trial};
   let size=fs::metadata(&trial).map_err(|_|"Compression output missing")?.len();
   if size<bytes{
    if best.as_path()!=input.as_path() {fs::remove_file(&best).map_err(|_|"Cannot clear compression trial")?;}
    best=trial;bytes=size;lossy=level!="lossless";
   }else{fs::remove_file(trial).map_err(|_|"Cannot clear compression trial")?;}
  }
  progress(0.95,"Checking output");
  cancelled(cancel)?;
  if best.as_path()==input.as_path(){
   fs::copy(&best,output).map_err(|_|"Cannot preserve original PDF")?;
   if target==0 || bytes>target {warnings.push("This document could not be made smaller with the selected preset.".into());}
  }else{fs::copy(&best,output).map_err(|_|"Cannot save compressed copy")?;}
  let checked=engine.request(json!({"action":"page_count","input":output,"password":password,"checkEncryption":true}),cancel)?;
  if checked["encrypted"]!=source["encrypted"] {return Err("Compression changed PDF protection".into())}
  if encrypted{warnings.push("已保留原件密码保护 / Preserved original PDF protection".into())}
  if source["pages"].as_u64().unwrap_or(0)==0 || checked["pages"]!=source["pages"]{return Err("Compression changed the page count".into())}
  if lossy{warnings.push("Lossy compression may change image quality, forms and annotations.".into());}
  if target>0 {
   let msg=if bytes<=target{"已达到大小上限 / Target met"}else{"未达到大小上限，已保留允许范围内最小的副本 / Target missed"};
   warnings.push(format!("{msg} · {bytes} / {target} B"));
  }
 },
 "rasterize"|"grayscale"=>{
  let info=engine.request(json!({"action":"info","input":input,"password":password}),cancel)?;
  let count=info["pages"].as_u64().ok_or("Invalid page count")? as usize;
  let selected=selected_pages(str_opt(options,"pages",""),count,true)?;let mut pages=Vec::with_capacity(selected.len());
  let mono=tool=="grayscale"&&str_opt(options,"colorMode","gray")=="mono";
  let dpi=options["dpi"].as_f64().unwrap_or(144.);
  // Preflight every selected page before producing large temporary images.
  for &i in &selected{let b=info["bounds"][i].as_array().ok_or("Missing page bounds")?;let n=|j:usize|b.get(j).and_then(Value::as_f64).unwrap_or(f64::NAN);let pixels=(n(2)-n(0))*(n(3)-n(1))*(dpi/72.).powi(2);if !pixels.is_finite()||pixels>40_000_000.{return Err("Page exceeds render memory limit; reduce DPI".into())}}
  let decrypted=temp.join("mono-input.pdf");if mono{engine.request(json!({"action":"unlock","input":input,"password":password,"output":decrypted}),cancel)?;}
  for (index,&page) in selected.iter().enumerate(){cancelled(cancel)?;let dest=temp.join(format!("raster-{index}.pdf"));
   if mono{let image=temp.join("mono-page.pbm");let mut cmd=engine.command("mutool",&[&decrypted],&[&image])?;cmd.args(["draw","-F","pbm","-c","mono","-r",&dpi.to_string(),"-o"]).arg(&image).arg(&decrypted).arg((page+1).to_string());engine.execute(cmd,cancel,300)?;engine.request(json!({"action":"images_pdf","inputs":[image],"output":dest}),cancel)?;fs::remove_file(image).map_err(|e|e.to_string())?;
   }else{let mut per=options.clone();per["pages"]=json!((page+1).to_string());engine.request(json!({"action":tool,"input":input,"password":password,"output":dest,"options":per}),cancel)?;}
   pages.push(dest);progress((index+1)as f64/selected.len()as f64*0.9,"Rendering pages");
  }
  merge_page_files(engine,&pages,"1-z",output,temp,cancel)?;
 },
 _=>{engine.request(json!({"action":tool,"inputs":inputs,"password":password,"output":output,"options":options}),cancel)?;}
 }
 if tool!="compress"&&output.is_file()&&ext(output)=="pdf"{engine.request(json!({"action":"info","input":output,"password":if tool=="protect"{str_opt(options,"newPassword","")}else{""}}),cancel)?;}
 Ok(warnings)
}
pub fn run_isolated(engine:&Engine,tool:&str,inputs:&[PathBuf],output:&Path,options:&Value,cancel:&Cancel,progress:&dyn Fn(f64,&str))->Result<(Vec<String>,Vec<String>,Vec<Value>),String>{
 validate(tool,inputs,options)?;cancelled(cancel)?;
 if output.exists(){return Err("Output already exists. Choose a new name.".into())}
 let parent=output.parent().ok_or("Invalid destination")?;
 let workspace=TempDir::new_in(parent).map_err(|_|"Could not create private task workspace")?;
 let target=workspace.path().join(output.file_name().ok_or("Invalid destination name")?);
 let progress_path=workspace.path().join("progress.json");
 let mut read=inputs.to_vec();
 // HTML resources remain local and inside the explicitly scoped source folder.
 for input in inputs{if matches!(ext(input).as_str(),"html"|"htm"){if let Some(dir)=input.parent(){read.push(dir.to_owned());}}}
 let tick=std::cell::Cell::new(std::time::Instant::now());
 let poll=||{if tick.get().elapsed()<std::time::Duration::from_millis(100){return}tick.set(std::time::Instant::now());if let Ok(file)=fs::File::open(&progress_path){use std::io::Read;let mut bytes=Vec::new();if file.take(4096).read_to_end(&mut bytes).is_ok(){if let Ok(value)=serde_json::from_slice::<Value>(&bytes){if let Some(p)=value["progress"].as_f64().filter(|p|p.is_finite()&&(0.0..=1.0).contains(p)){let phase=match value["message"].as_str(){Some(m @ ("Preparing PDF"|"Compressing PDF"|"Checking output"))=>m,_=>"Processing locally"};progress(p,phase);}}}}};
 let result=engine.worker_progress(json!({"mode":"job","tool":tool,"inputs":inputs,"output":target,"options":options,"progress":progress_path}),&read.iter().map(PathBuf::as_path).collect::<Vec<_>>(),&[workspace.path()],cancel,&poll)?;
 cancelled(cancel)?;validate_output_tree(&target,0)?;
 // The parser reports warnings, never authoritative paths to publish.
 let warnings=result["warnings"].as_array().ok_or("Invalid worker report")?.iter().map(|v|v.as_str().map(str::to_owned).ok_or("Invalid worker warning")).collect::<Result<Vec<_>,_>>()?;
 let report=result["review"].as_array().map(|r|r.iter().take(20).cloned().collect()).unwrap_or_default();
 cancelled(cancel)?;publish_output(&target,output)?;Ok((vec![output.to_string_lossy().into()],warnings,report))
}
fn validate_output_tree(path:&Path,depth:usize)->Result<(),String>{
 if depth>32{return Err("Output directory nesting exceeds limit".into())}
 let meta=fs::symlink_metadata(path).map_err(|_|"Missing task output")?;
 if meta.file_type().is_symlink(){return Err("Symbolic links are not valid task outputs".into())}
 #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if meta.file_attributes()&0x400!=0{return Err("Reparse points are not valid task outputs".into())}}
 if meta.is_dir(){for entry in fs::read_dir(path).map_err(|_|"Unreadable task output")?{validate_output_tree(&entry.map_err(|_|"Unreadable task output")?.path(),depth+1)?;}}
 else if !meta.is_file(){return Err("Invalid task output type".into())}Ok(())
}
fn publish_output(stage:&Path,output:&Path)->Result<(),String>{
 let parent=output.parent().ok_or("Invalid destination")?;
 if stage.is_file(){sync_staged_file(stage).map_err(|e|e.to_string())?;if fs::hard_link(stage,output).is_err(){let f=tempfile::NamedTempFile::new_in(parent).map_err(|e|e.to_string())?;fs::copy(stage,f.path()).map_err(|e|e.to_string())?;f.as_file().sync_all().map_err(|e|e.to_string())?;f.persist_noclobber(output).map_err(|e|e.to_string())?;}}
 else if stage.is_dir(){
  #[cfg(target_os="macos")] {use std::os::unix::ffi::OsStrExt;let source=std::ffi::CString::new(stage.as_os_str().as_bytes()).map_err(|_|"Invalid output")?;let dest=std::ffi::CString::new(output.as_os_str().as_bytes()).map_err(|_|"Invalid output")?;if unsafe{libc::renamex_np(source.as_ptr(),dest.as_ptr(),libc::RENAME_EXCL)}!=0{return Err(std::io::Error::last_os_error().to_string())}}
  #[cfg(windows)] {use std::os::windows::ffi::OsStrExt;let source:Vec<_>=stage.as_os_str().encode_wide().chain(Some(0)).collect();let dest:Vec<_>=output.as_os_str().encode_wide().chain(Some(0)).collect();if unsafe{windows_sys::Win32::Storage::FileSystem::MoveFileExW(source.as_ptr(),dest.as_ptr(),windows_sys::Win32::Storage::FileSystem::MOVEFILE_WRITE_THROUGH)}==0{return Err(std::io::Error::last_os_error().to_string())}}
  #[cfg(not(any(target_os="macos",windows)))] return Err("Atomic directory publication is unsupported on this platform".into());
 }else{return Err("No output produced".into())}Ok(())
}
pub fn run(engine:&Engine,tool:&str,inputs:&[PathBuf],output:&Path,options:&Value,cancel:&Cancel,progress:&dyn Fn(f64,&str))->Result<(Vec<String>,Vec<String>,Vec<Value>),String>{
 validate(tool,inputs,options)?;cancelled(cancel)?;
 if output.exists(){return Err("Output already exists. Choose a new name.".into())}let parent=output.parent().ok_or("Invalid destination")?;if !parent.is_dir(){return Err("Destination folder does not exist".into())}
 let work=TempDir::new_in(parent).map_err(|e|e.to_string())?;let stage=work.path().join(output.file_name().ok_or("Invalid destination name")?);
 let mut report=Vec::new();let batch=inputs.len()>1&&tool!="merge"&&tool!="images_pdf";let mut warnings=Vec::new();
 if batch{fs::create_dir(&stage).map_err(|e|e.to_string())?;for (i,input)in inputs.iter().enumerate(){let suffix=match tool{"to_docx"=>"docx","to_pptx"=>"pptx","to_xlsx"=>"xlsx","to_txt"=>"txt","to_md"=>"md","to_epub"=>"epub","file_images"|"to_images"|"split"=>"",_=>"pdf"};let stem=format!("{:03}-{}",i+1,input.file_stem().unwrap_or_default().to_string_lossy());let dest=if suffix.is_empty(){stage.join(stem)}else{stage.join(format!("{stem}.{suffix}"))};let per=tempfile::tempdir_in(work.path()).map_err(|e|e.to_string())?;warnings.extend(one(&mut report,engine,tool,&[input.clone()],&dest,per.path(),options,cancel,&|p,m|progress((i as f64+p)/inputs.len()as f64,m))?);}}
 else{warnings.extend(one(&mut report,engine,tool,inputs,&stage,work.path(),options,cancel,progress)?);}
 cancelled(cancel)?;
 if stage.is_file(){sync_staged_file(&stage).map_err(|e|e.to_string())?;if fs::hard_link(&stage,output).is_err(){let f=tempfile::NamedTempFile::new_in(parent).map_err(|e|e.to_string())?;fs::copy(&stage,f.path()).map_err(|e|e.to_string())?;f.as_file().sync_all().map_err(|e|e.to_string())?;f.persist_noclobber(output).map_err(|e|e.to_string())?;}}else if stage.is_dir(){fs::create_dir(output).map_err(|e|e.to_string())?;for entry in fs::read_dir(&stage).map_err(|e|e.to_string())?{let entry=entry.map_err(|e|e.to_string())?;if let Err(e)=fs::rename(entry.path(),output.join(entry.file_name())){let _=fs::remove_dir_all(output);return Err(e.to_string())}}}else{return Err("No output produced".into())}
 warnings.sort();warnings.dedup();Ok((vec![output.to_string_lossy().into()],warnings,report))
}

pub fn preview(engine:&Engine,tool:&str,inputs:&[PathBuf],options:&Value,cache:&Path,cancel:Cancel)->Result<Value,String>{
 cancelled(&cancel)?;validate(tool,inputs,options)?;let password=str_opt(options,"password","");
 if ext(&inputs[0])!="pdf"{return Ok(json!({"pages":0,"selected":inputs.len(),"message":"Input files will be converted locally. Review the output before sharing."}));}
 let sources=if tool=="merge"{inputs}else{&inputs[..1]};
 let info=engine.request(json!({"action":"page_count","inputs":sources,"password":password}),&cancel)?;
 let count=info["pages"].as_u64().ok_or("Invalid page count")?as usize;let mut selected=selected_pages(str_opt(options,"pages",""),count,tool!="delete")?;
 if tool=="blank_page" && count>=20000{return Err("Too many pages".into())}
 let mut remaining=None;
 if matches!(tool,"delete"|"rotate"|"resize"|"crop"|"watermark"|"remove_watermark"){
  let mut seen=std::collections::HashSet::new();
  selected.retain(|p|seen.insert(*p));
  if tool=="delete"{
   let first=(0..count).find(|p|!seen.contains(p)).ok_or("Cannot delete every page")?;
   remaining=Some((count-seen.len(),first+1));
  }
 }
 let mut first=*selected.first().ok_or("No pages to preview")?;let mut affected=0;let mut instances=0;
 if let Some((_,kept))=remaining{first=kept-1;}
 if tool=="clear_reviews"{
  let summary=engine.request(json!({"action":"review_summary","input":inputs[0],"password":password,"options":options}),&cancel)?;
  first=summary["first"].as_u64().filter(|v|(*v as usize)<count).ok_or("Invalid review page")? as usize;
  affected=summary["affected"].as_u64().ok_or("Invalid review summary")? as usize;
  instances=summary["instances"].as_u64().ok_or("Invalid review count")?;
 }
 if tool=="remove_watermark"{let result=engine.request(json!({"action":"watermark_matches","input":inputs[0],"password":password,"options":options}),&cancel)?;let matched=result["matches"].as_array().ok_or("Invalid watermark results")?;if matched.is_empty(){return Err("No matching independent watermark found".into())}first=matched[0]["page"].as_u64().ok_or("Invalid matched page")?as usize;affected=matched.len();instances=result["count"].as_u64().unwrap_or(0);}

 let dir=tempfile::Builder::new().prefix("preview-").tempdir_in(cache).map_err(|e|e.to_string())?;let image=dir.path().join("preview.png");
 let mut sample_sizes=None;let mut original=None;
 let visual=["page_numbers","clear_reviews","compress","rotate","crop","resize","watermark","remove_watermark","grayscale","rasterize"];
 if visual.contains(&tool){
  let single=dir.path().join("source.pdf");engine.request(json!({"action":"extract","input":inputs[0],"password":password,"output":single,"options":{"pages":(first+1).to_string()}}),&cancel)?;
  let pdf=dir.path().join("preview.pdf");let mut opts=options.clone();opts["targetBytes"]=json!(0);opts["pages"]=json!("1");opts["password"]=json!("");
  // Windows native tools may recreate intermediate files. Use the same
  // private workspace and AppContainer as the complete conversion.
  #[cfg(windows)]
  run_isolated(engine,tool,std::slice::from_ref(&single),&pdf,&opts,&cancel,&|_,_|{})?;
  #[cfg(not(windows))]
  one(&mut Vec::new(),engine,tool,std::slice::from_ref(&single),&pdf,dir.path(),&opts,&cancel,&|_,_|{})?;
  if matches!(tool,"compress"|"remove_watermark"){
   let before=dir.path().join("before.png");
   engine.request(json!({"action":"render","input":single,"page":0,"scale":1.6,"output":before}),&cancel)?;
   original=Some(before);
  }
  if tool=="compress"{
   sample_sizes=Some([fs::metadata(&single).map_err(|e|e.to_string())?.len(),fs::metadata(&pdf).map_err(|e|e.to_string())?.len()]);}
  engine.request(json!({"action":"render","input":pdf,"page":0,"scale":if original.is_some(){1.6}else{1.0},"output":image}),&cancel)?;
 }else{engine.request(json!({"action":"render","input":inputs[0],"password":password,"page":first,"scale":1.0,"output":image}),&cancel)?;}
 cancelled(&cancel)?;
 // Keep only the small preview image. Intermediate PDFs disappear with the TempDir.
 let kept=cache.join(format!("preview-image-{}.png",uuid::Uuid::new_v4()));fs::rename(&image,&kept).map_err(|e|e.to_string())?;
 let before=if let Some(p)=original{
  let path=cache.join(format!("preview-image-{}.png",uuid::Uuid::new_v4()));
  fs::rename(p,&path).map_err(|_|"Cannot save comparison")?;Some(path)
 }else{None};
 trim_previews(cache,&kept);
 Ok(json!({"original":before,"remaining":remaining,"sampleSizes":sample_sizes,"pages":count,"selected":selected.len(),"affected":affected,"instances":instances,"message":if visual.contains(&tool){"First selected page after processing"}else{"Source page preview; conversion fidelity must be checked in the output"},"image":kept}))
}

pub fn watermark_candidates(engine:&Engine,input:&Path,password:&str,page:usize,cache:&Path)->Result<Value,String>{
 validate("remove_watermark",&[input.to_path_buf()],&json!({}))?;let cancel=crate::engine::fresh_cancel();let mut data=engine.request(json!({"action":"watermark_candidates","input":input,"password":password,"page":page}),&cancel)?;
 let image=cache.join(format!("preview-image-{}.png",uuid::Uuid::new_v4()));engine.request(json!({"action":"render","input":input,"password":password,"page":page,"scale":1.0,"output":image}),&cancel)?;trim_previews(cache,&image);data["image"]=json!(image);Ok(data)
}

fn trim_previews(cache:&Path,kept:&Path){let mut old:Vec<_>=fs::read_dir(cache).into_iter().flatten().flatten().filter(|e|e.file_name().to_string_lossy().starts_with("preview-image-")&&e.path()!=kept).collect();old.sort_by_key(|e|e.metadata().and_then(|m|m.modified()).ok());let remove=old.len().saturating_sub(7);for e in old.into_iter().take(remove){let _=fs::remove_file(e.path());}}

// Windows FlushFileBuffers requires write access. Do not truncate the staged output.
fn sync_staged_file(path: &Path) -> std::io::Result<()> {
 fs::OpenOptions::new().write(true).open(path)?.sync_all()
}

#[cfg(test)]
mod durability_tests {
 use super::*;
 #[test]
 fn staged_output_flush_preserves_bytes_and_does_not_create_missing_files() {
  let dir = tempfile::tempdir().unwrap();
  let path = dir.path().join("输出.pdf");
  let content = b"%PDF-1.7\nverified staged bytes\n";
  fs::write(&path, content).unwrap();
  sync_staged_file(&path).unwrap();
  assert_eq!(fs::read(&path).unwrap(), content);
  let missing = dir.path().join("missing.pdf");
  assert!(sync_staged_file(&missing).is_err());
  assert!(!missing.exists());
 }
}
