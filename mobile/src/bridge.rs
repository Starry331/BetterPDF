//! Native-only engine validation client. Nothing here is exposed to a WebView.
use crate::{
    lan::{Client, Host},
    office,
    pdf::Document,
};
use bpdf_core::{fresh_cancel, Cancel};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::{
    ffi::{c_char, CStr, CString},
    fs,
    path::Path,
    sync::{atomic::Ordering, Arc, OnceLock},
};
use tempfile::{TempDir, TempPath};
type Answer = Result<Value, String>;

struct Workspace {
    recovery: Option<std::path::PathBuf>,
    pdf: Option<Arc<Document>>,
    host: Option<Host>,
    client: Option<Client>,
    files: TempDir,
    office: Option<TempPath>,
    pdf_undo: Vec<Arc<TempPath>>,
    pdf_redo: Vec<Arc<TempPath>>,
    undo: Vec<TempPath>,
    redo: Vec<TempPath>,
    revision: u64,
    office_excerpt: Option<String>,
    source_warnings: Vec<String>,
    id: String,
    share: Option<TempDir>,
    previews: bpdf_core::cache::Recent<(String,u64,u32), Arc<TempPath>>,
    print: Option<(String, TempDir, Option<TempPath>)>,
}
impl Workspace {
    fn new() -> Result<Self, String> {
        Ok(Self {
            recovery: None,
            pdf: None,
            host: None,
            client: None,
            office: None,
            pdf_undo: vec![],
            pdf_redo: vec![],
            undo: vec![],
            redo: vec![],
            revision: 0,
            office_excerpt: None,
            source_warnings: Vec::new(),
            id: String::new(),
            files: tempfile::tempdir().map_err(|_| "Cannot create workspace")?,
            share: None,
            print: None,
            previews: bpdf_core::cache::Recent::new(48 << 20, 6),
        })
    }
    fn reset(&mut self) {
        self.previews.clear();
        self.host = None;
        if let Some(client) = self.client.take() {
            client.connections.close()
        }
        if let Some(doc) = &self.pdf {
            doc.detach();
        }
        self.pdf = None;
        self.office = None;
        self.pdf_undo.clear();
        self.pdf_redo.clear();
        self.undo.clear();
        self.redo.clear();
        self.office_excerpt=None;
        self.source_warnings.clear();
        self.revision = 0;
        self.id = uuid::Uuid::new_v4().to_string();
    }
    fn summary(&self) -> Answer {
        if let Some(path) = &self.office {
            let p = office::page(path, 0, "", "")?;
            return Ok(self.office_summary(path, p));
        }
        self.pdf_summary()
    }
    fn office_summary(&self, path: &Path, p: office::Page) -> Value {
        json!({"documentId":self.id,"revision":self.revision,"format":office::format(path),"items":p.items,"total":p.total,"parts":p.parts,"labels":p.labels,"canUndo":!self.undo.is_empty(),"canRedo":!self.redo.is_empty()})
    }
    fn pdf_summary(&self) -> Answer {
        let doc = self.pdf.as_ref().ok_or("Open a PDF first")?;
        let (rev, pages) = doc.info();
        let size = doc
            .copy(rev)
            .ok()
            .and_then(|file| fs::metadata(&*file).ok())
            .map(|m| m.len());
        Ok(
            json!({"documentId":self.id,"revision":self.client.as_ref().and_then(|c|c.revision).unwrap_or(rev),"canUndo":!self.pdf_undo.is_empty(),"canRedo":!self.pdf_redo.is_empty(),"pages":pages,"bytes":size,"format":"pdf","guest":self.client.is_some(),"hosting":self.host.is_some()}),
        )
    }
    fn remember_pdf(&mut self, old: Arc<TempPath>) {
        if self.host.is_some() || self.client.is_some() {
            return;
        }
        self.pdf_redo.clear();
        self.pdf_undo.push(old);
        let mut budget = 128u64 * 1024 * 1024;
        let keep = self
            .pdf_undo
            .iter()
            .rev()
            .take(12)
            .take_while(|p| {
                let size = fs::metadata(&****p).map(|m| m.len()).unwrap_or(u64::MAX);
                if size > budget {
                    return false;
                }
                budget -= size;
                true
            })
            .count();
        self.pdf_undo.drain(..self.pdf_undo.len() - keep);
    }
    fn publish(
        &mut self,
        source: &Path,
        suffix: &str,
        warnings: Vec<String>,
        cancel: &Cancel,
    ) -> Answer {
        let share = tempfile::tempdir_in(self.files.path()).map_err(|_| "Storage unavailable")?;
        let dest = share.path().join(format!("Better PDF.{suffix}"));
        let bytes = fs::copy(source, &dest).map_err(|_| "Export failed")?;
        bpdf_core::cancelled(cancel)?;
        self.share = Some(share);
        Ok(json!({"path":dest,"bytes":bytes,"warnings":warnings}))
    }
    // Office import reflows the whole document. Do not attribute a paragraph
    // or a worksheet to a particular PDF page unless the mapping is known.
    fn excerpt(path:&Path)->String {
        let Ok(page)=office::page(path,0,"","") else {return "无法提取源文件内容".into()};
        let mut content=String::new();
        for item in page.items {
            if !item.label.is_empty(){content.push_str(&item.label);content.push(' ');}
            content.extend(item.text.chars().take(1000));
            content.push('\n');
            if content.len()>3000 {break}
        }
        content.chars().take(1000).collect()
    }
    fn publish_office_pdf(&mut self,doc:&Document,source:String,mut warnings:Vec<String>,cancel:&Cancel)->Answer{
        let (rev,pages)=doc.info();
        let output=doc.copy(rev)?;
        let sample=doc.text(rev,0,cancel).unwrap_or_default();
        let reason=format!("源文件开头与输出首页抽查，共 {pages} 页。重排后无法自动确认逐页对应。");
        if sample.trim().is_empty() && !source.trim().is_empty(){warnings.push("第 1 页未提取到文字，请核对原件。".into())}
        let mut result=self.publish(&output,"pdf",warnings,cancel)?;
        let mut row=json!({"page":1,"reason":reason,"office":true,"source":source,
            "output":sample.chars().take(1000).collect::<String>()});
        if let Some(folder)=self.share.as_ref() {
            let file=folder.path().join("office-result.png");
            if let Ok(image)=doc.render(rev,0,1.25,cancel) {
                if fs::write(&file,image).is_ok(){row["preview"]=json!(file)}
            }
        }
        bpdf_core::cancelled(cancel)?;
        result["review"]=json!([row]);
        Ok(result)
    }
    fn office_file(&self, ext: &str) -> Result<TempPath, String> {
        tempfile::Builder::new()
            .suffix(&format!(".{ext}"))
            .tempfile_in(self.files.path())
            .map(|f| f.into_temp_path())
            .map_err(|_| "Cannot create Office copy".into())
    }
    fn exchange(
        &mut self,
        client: &mut Client,
        edit: Option<(Value, u64)>,
        cancel: &Cancel,
    ) -> Result<Option<Arc<Document>>, String> {
        let Some(s) = client.exchange(edit, self.files.path())? else {
            return Ok(None);
        };
        let file = TempPath::try_from_path(s.path).map_err(|_| "Invalid snapshot")?;
        let pdf = Document::received(file, self.files.path())?;
        bpdf_core::cancelled(cancel)?;
        if client.revision.is_some() && self.pdf.is_some() && !self.id.is_empty() {
            self.checkpoint(&**pdf.copy(0)?, "pdf")?;
        }
        client.accepted(s.revision);
        Ok(Some(Arc::new(pdf)))
    }
    fn checkpoint(&self, path: &Path, ext: &str) -> Result<(), String> {
        if let Some(root) = &self.recovery {
            crate::recovery::put(root, &format!("{}.{}", self.id, ext), path)?;
        }
        Ok(())
    }
    fn dispatch(&mut self, q: &Value, cancel: &Cancel) -> Answer {
        if let Some(root) = q["recoveryRoot"].as_str() {
            self.recovery = Some(root.into())
        }
        let cmd = q["op"].as_str().unwrap_or("");
        if cmd == "print" {
            let mut request=q.clone();
            request["op"]=json!(if self.pdf.is_some() {"save"} else {"office_pdf"});
            let mut out=self.run(&request,cancel)?;
            let directory=self.share.take().ok_or("Missing print file")?;
            let path=directory.path().join("Better PDF.pdf");
            if out["path"]!=json!(path) {return Err("Missing print file".into())}
            let pages=if let Some(document)=&self.pdf {document.info().1}
                else {Document::import(&path,"",self.files.path())?.info().1};
            let id=uuid::Uuid::new_v4().to_string();
            out["printId"]=json!(id);
            out["pages"]=json!(pages);
            self.print=Some((id,directory,None));
            return Ok(out)
        }
        if matches!(cmd,"printRange"|"finishPrint") {
            let (_,directory,selection)=self.print.as_mut().filter(|(id,_,_)|q["printId"]==*id)
                .ok_or("Print session ended")?;
            if cmd=="finishPrint" {self.print=None;return Ok(json!({}))}
            let doc=Document::import(&directory.path().join("Better PDF.pdf"),"",self.files.path())?;
            let pages=doc.configured(doc.info().0,0,"batch_extract",q,cancel)?;
            let dest=directory.path().join(format!("{}.pdf",uuid::Uuid::new_v4()));
            *selection=Some(pages.persist_noclobber(&dest).map_err(|_|"Print staging failed")
                .and_then(|_|TempPath::try_from_path(dest.clone()).map_err(|_|"Invalid print file"))?);
            return Ok(json!({"path":dest}))
        }
        if cmd == "storage" {
            let root = self.recovery.as_ref().ok_or("Recovery unavailable")?;
            let mut stats = crate::typing::run(root, "", &json!({"action":"stats"}))?;
            if q["clearCache"]==true {self.previews.clear()}
            stats["cacheBytes"] = json!(self.previews.bytes()+self.pdf.as_ref().map_or(0, |pdf| pdf.cache_bytes(q["clearCache"] == true)));
            return Ok(stats);
        }
        if matches!(cmd, "recoveries" | "recover" | "forgetRecovery") {
            if self.office.is_some() || self.pdf.is_some() {
                return Err("请先关闭当前文档".into());
            }
            let root = self.recovery.as_ref().ok_or("Recovery unavailable")?;
            if cmd == "recoveries" {
                return Ok(json!({"entries":crate::recovery::list(root)?}));
            }
            let key = q["key"].as_str().ok_or("Missing key")?;
            let file = crate::recovery::file(root, key)?;
            if cmd == "forgetRecovery" {
                crate::recovery::remove(root, key)?;
                return Ok(json!({}));
            }
            let mut result = self.run(
                &json!({"op":"open","path":file,"password":q["password"]}),
                cancel,
            )?;
            self.id = key.split('.').next().unwrap().to_string();
            result["documentId"] = json!(self.id);
            if let Some(doc) = &self.pdf {
                doc.journal(self.recovery.as_ref().unwrap(), &self.id)
            }
            return Ok(result);
        }
        let result = self.run(q, cancel)?;
        if matches!(cmd, "open" | "join" | "sync" | "note" | "widget") {
            if let (Some(root), Some(doc)) = (&self.recovery, &self.pdf) {
                doc.journal(root, &self.id);
            }
        }
        Ok(result)
    }
    fn run(&mut self, q: &Value, cancel: &Cancel) -> Answer {
        let arg = |k: &str| q[k].as_str().ok_or_else(|| format!("Missing {k}"));
        let command = arg("op")?;
        let page =
            u32::try_from(q["page"].as_u64().unwrap_or_default()).map_err(|_| "Invalid page")?;
        if command == "scan_page" { return crate::scanner::page(q,cancel); }
        if command == "scan_finish" {
            if self.office.is_some() || self.pdf.is_some(){return Err("请先关闭当前文档".into())}
            let files:Vec<std::path::PathBuf>=serde_json::from_value(q["files"].clone()).map_err(|_|"无效照片")?;
            if !(1..=60).contains(&files.len()){return Err("每次扫描支持 1–60 页".into())}
            let mut total=0;
            for src in &files {
                let meta=fs::symlink_metadata(src).map_err(|_|"照片不存在")?;
                total+=meta.len();
                if !meta.is_file() || meta.len()>32<<20 || total>384<<20 || !src.ends_with("final.jpg"){
                    return Err("请减少扫描页数或图片尺寸".into())
                }
            }
            let temp=tempfile::tempdir_in(self.files.path()).map_err(|_|"存储不足")?;
            let pdf=temp.path().join("scan.pdf");
            crate::engine::convert(&files,&vec![2;files.len()],&pdf,false,cancel)?;
            let next=Document::import(&pdf,"",self.files.path())?;
            bpdf_core::cancelled(cancel)?;
            self.reset();
            self.checkpoint(&pdf,"pdf")?;
            self.pdf=Some(Arc::new(next));
            return self.summary()
        }
        if command == "create" {
            if self.office.is_some() || self.pdf.is_some() {
                return Err("请先关闭当前文档".into());
            }
            let ext = arg("format")?;
            if !matches!(ext, "docx" | "xlsx") {
                return Err("未知文档类型".into());
            }
            let out = self.office_file(ext)?;
            crate::new_office::create(&out, ext)?;
            let first = office::page(&out, 0, "", "")?;
            bpdf_core::cancelled(cancel)?;
            self.reset();
            self.checkpoint(&out,ext)?;
            let info = self.office_summary(&out, first);
            self.office = Some(out);
            return Ok(info);
        }
        if command == "open" {
            let src = Path::new(arg("path")?);
            let ext = office::format(src);
            if matches!(ext.as_str(), "docx" | "xlsx" | "pptx") && q["convert"] != true {
                let m = fs::symlink_metadata(src).map_err(|_| "File unavailable")?;
                if !m.is_file() || m.len() > 512 * 1024 * 1024 {
                    return Err("Invalid Office file".into());
                }
                let out = self.office_file(&ext)?;
                fs::copy(src, &out).map_err(|_| "Cannot copy Office file")?;
                let first = office::page(&out, 0, "", "").map_err(|_| "Invalid Office file")?;
                bpdf_core::cancelled(cancel)?;
                self.reset();
                let info = self.office_summary(&out, first);
                self.office = Some(out);
                return Ok(info);
            } else {
                let doc = if ext == "pdf" {
                    Document::import(src, q["password"].as_str().unwrap_or(""), self.files.path())?
                } else {
                    crate::engine::import(src, self.files.path(), cancel)?
                };
                bpdf_core::cancelled(cancel)?;
                self.reset();
                if matches!(ext.as_str(),"docx"|"xlsx"|"pptx"){
                    self.office_excerpt=Some(Self::excerpt(src));
                    self.source_warnings=crate::export::office_review(src);
                    self.source_warnings.push("按内容重排，请核对分页、公式和图表。".into());
                }
                self.pdf = Some(Arc::new(doc));
            }
            return self.summary();
        }
        if command == "join" {
            let mut c = Client::new(arg("code")?.trim())?;
            let pdf = self
                .exchange(&mut c, None, cancel)?
                .ok_or("Missing snapshot")?;
            if let Some(root) = &self.recovery {
                c.resume_at(root)?;
            }
            self.reset();
            self.client = Some(c);
            self.pdf = Some(pdf);
            return self.summary();
        }
        if q["documentId"] != self.id {
            return Err("Document closed".into());
        }
        if command == "suspend" {
            self.reset();
            return Ok(json!({}));
        }
        if command == "close" {
            if let Some(root) = &self.recovery {
                let ext = self
                    .office
                    .as_ref()
                    .map(|p| office::format(p))
                    .unwrap_or_else(|| "pdf".to_owned());
                if let Some(doc) = &self.pdf {
                    doc.detach();
                }
                if let Err(e) = crate::recovery::remove(root, &format!("{}.{}", self.id, ext)) {
                    if let Some(doc) = &self.pdf {
                        doc.journal(root, &self.id);
                    }
                    return Err(e);
                }
            }
            self.reset();
            self.share = None;
            let _ = fs::remove_file(self.files.path().join("Preview.png"));
            return Ok(json!({}));
        }
        if command == "info" {
            return self.summary();
        }
        if command == "draft" {
            let text = self.client.as_ref().and_then(Client::draft_text);
            return Ok(json!({"text":text,"status":self.client.as_ref().map(Client::draft_status)}));
        }
        if command == "leave" {
            self.host = None;
            if let Some(client) = self.client.take() {
                client.connections.close()
            }
            return self.summary();
        }
        let rev = q["revision"].as_u64().ok_or("Missing revision")?;
        if let Some(path) = &self.office {
            if rev != self.revision {
                return Err("Office document changed".into());
            }
            let ext = office::format(path);
            // Reopen the current filtered page once, instead of opening the
            // first page and immediately reparsing the archive with "list".
            let view = |file: &Path| office::page(
                file,
                q["offset"].as_u64().unwrap_or(0) as usize,
                q["query"].as_str().unwrap_or(""),
                q["part"].as_str().unwrap_or(""),
            );
            match command {
                "save" => return self.publish(&path.to_path_buf(), &ext, vec![], cancel),
                "office_pdf" => {
                    let pdf = crate::engine::import(path, self.files.path(), cancel)?;
                    let mut notes=crate::export::office_review(path);
                    notes.push("按内容重排，公式显示为表达式。请核对分页、图片和图表。".into());
                    return self.publish_office_pdf(&pdf,Self::excerpt(path),notes,cancel);
                }
                "undo" | "redo" => {
                    let (from, to) = if command == "undo" {
                        (&mut self.undo, &mut self.redo)
                    } else {
                        (&mut self.redo, &mut self.undo)
                    };
                    let previous = from.last().ok_or("No history")?;
                    let first = view(previous)?;
                    bpdf_core::cancelled(cancel)?;
                    if let Some(root) = &self.recovery {
                        crate::recovery::put(root, &format!("{}.{}", self.id, ext), previous)?;
                    }
                    to.push(self.office.replace(from.pop().unwrap()).unwrap());
                    self.revision += 1;
                    return Ok(self.office_summary(self.office.as_ref().unwrap(), first));
                }
                "list" => {
                    return Ok(json!(view(path)
                    .map_err(|_| "Cannot read Office page")?))
                }
                "edit" => {
                    // The shared OOXML writer uses create_new to protect existing files.
                    let dest = self
                        .files
                        .path()
                        .join(format!("{}.{ext}", uuid::Uuid::new_v4()));
                    let new =
                        TempPath::try_from_path(dest).map_err(|_| "Invalid Office destination")?;
                    let id = q["id"]
                        .as_u64()
                        .filter(|n| *n <= 100002)
                        .ok_or("Invalid item")? as usize;
                    let value = arg("text")?;
                    let kind = match arg("kind")? {
                        "auto" if ext == "xlsx" && value.starts_with('=') => "formula",
                        "auto" if ext == "xlsx" => {
                            // Keep identifiers such as 0012 and long account numbers verbatim.
                            let unsigned = value.strip_prefix('-').unwrap_or(value);
                            let digits = unsigned.bytes().filter(u8::is_ascii_digit).count();
                            let numeric = digits <= 15 && !unsigned.starts_with('+')
                                && (!unsigned.starts_with('0') || unsigned == "0" || unsigned.starts_with("0."))
                                && value.parse::<f64>().is_ok_and(f64::is_finite);
                            if numeric { "number" } else { "text" }
                        }
                        kind => kind,
                    };
                    office::edit(path, &new, id, value, kind, &q["style"])
                        .map_err(|_| "Cannot edit this item")?;
                    let first =
                        view(&new).map_err(|_| "Cannot reopen edited file")?;
                    bpdf_core::cancelled(cancel)?;
                    self.checkpoint(&new, &ext)?;
                    self.redo.clear();
                    self.undo.push(self.office.replace(new).unwrap());
                    let mut budget = 128u64 * 1024 * 1024;
                    let keep = self
                        .undo
                        .iter()
                        .rev()
                        .take(12)
                        .take_while(|p| {
                            let size = fs::metadata(&***p).map(|m| m.len()).unwrap_or(u64::MAX);
                            if size > budget {
                                return false;
                            }
                            budget -= size;
                            true
                        })
                        .count();
                    self.undo.drain(..self.undo.len() - keep);
                    self.revision += 1;
                    return Ok(self.office_summary(self.office.as_ref().unwrap(), first));
                }
                _ => return Err("Unsupported Office operation".into()),
            }
        }
        let doc = self.pdf.clone().ok_or("No PDF")?;
        let note = || {
            if command == "widget" {
                json!({"kind":"widget","widget":q["widget"],"value":q["value"],"page":page})
            } else {
                json!({"kind":"note","text":q["text"],"page":page,"rect":[32,32,50,50]})
            }
        };
        if self.client.is_some() && matches!(command, "sync" | "note" | "widget") {
            let mut client = self.client.take().unwrap();
            let result = self.exchange(
                &mut client,
                (command != "sync").then(|| (note(), rev)),
                cancel,
            );
            self.client = Some(client);
            if let Some(next) = result? {
                // A received PDF starts at local revision zero even when the
                // host advanced. Never reuse pixels from the previous snapshot.
                self.previews.clear();
                self.pdf = Some(next)
            }
            return self.summary();
        }
        let local = if let Some(c) = &self.client {
            if c.revision != Some(rev) {
                return Err("Outdated revision".into());
            }
            doc.info().0
        } else {
            rev
        };
        let pinned = doc.copy(local)?;
        // Import a second file for a one-shot conversion. Keep the active
        // document, undo stack, LAN connection and recovery journal untouched.
        if command == "convert_input" {
            let src = Path::new(arg("path")?);
            let temp = tempfile::tempdir_in(self.files.path()).map_err(|_| "Storage unavailable")?;
            let ext = office::format(src);
            let input = if ext == "pdf" {
                Document::import(src, q["password"].as_str().unwrap_or(""), temp.path())?
            } else {
                crate::engine::import(src, temp.path(), cancel)?
            };
            bpdf_core::cancelled(cancel)?;
            let (revision, pages) = input.info();
            let mut warnings = Vec::new();
            if matches!(ext.as_str(), "docx" | "pptx" | "xlsx") {
                warnings.extend(crate::export::office_review(src));
                warnings.push("按内容重排，请核对分页、图片、公式和图表。".into());
            }
            if q["kind"] == "file_images" {
                let png = temp.path().join("page.png");
                fs::write(&png, input.render(revision, page, 1.75, cancel)?)
                    .map_err(|_| "Cannot save image")?;
                if pages > 1 {
                    warnings.push(format!("仅导出第 {} 页，共 {} 页。", page + 1, pages));
                }
                return self.publish(&png, "png", warnings, cancel);
            }
            if matches!(ext.as_str(),"docx"|"pptx"|"xlsx") {
                return self.publish_office_pdf(&input,Self::excerpt(src),warnings,cancel)
            }
            let pdf = input.copy(revision)?;
            return self.publish(&pdf, "pdf", warnings, cancel);
        }
        match command {
            "undo" | "redo" => {
                if self.host.is_some() || self.client.is_some() {
                    return Err("协作中不能回退共享文档".into());
                }
                let (from, to) = if command == "undo" {
                    (&mut self.pdf_undo, &mut self.pdf_redo)
                } else {
                    (&mut self.pdf_redo, &mut self.pdf_undo)
                };
                doc.restore(
                    local,
                    from.last().ok_or("没有可恢复的版本")?.clone(),
                    cancel,
                )?;
                from.pop();
                to.push(pinned);
                self.summary()
            }
            "page_grid" => {
                use base64::{Engine as _,engine::general_purpose::STANDARD};
                let mut images=Vec::new();
                for n in page..doc.info().1.min(page.saturating_add(12)){
                    bpdf_core::cancelled(cancel)?;
                    match doc.render(local,n,0.18,cancel){
                        Ok(bytes) if bytes.len()<120_000=>images.push(STANDARD.encode(bytes)),
                        _=>images.push(String::new()),
                    }
                }
                bpdf_core::cancelled(cancel)?;
                Ok(json!({"images":images}))
            }
            "pick_object" => {
                let x = q["x"].as_f64().ok_or("Missing x")? * 1_000_000.;
                let y = q["y"].as_f64().ok_or("Missing y")? * 1_000_000.;
                let items = doc.objects(local, page, cancel)?;
                let hit = items.as_array().into_iter().flatten().filter_map(|row| {
                    let b = row["box"].as_array()?;
                    let (l, t, r, bottom) = (b.first()?.as_f64()?, b.get(1)?.as_f64()?,
                        b.get(2)?.as_f64()?, b.get(3)?.as_f64()?);
                    // Prefer a text line over the scanned background behind it.
                    if x < l || y < t || x > r || y > bottom { return None; }
                    Some((row["kind"] == "image", (r - l) * (bottom - t), row))
                }).min_by(|a,b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
                Ok(json!({"item":hit.map(|(_,_,row)|row)}))
            }
            "objects" => Ok(json!({"items":doc.objects(local,page,cancel)?.as_ref()})),
            "editObject" => {
                if self.client.is_some() || self.host.is_some() {
                    return Err("请先结束协作再编辑页面对象".into());
                }
                doc.edit_object(local, page, q, cancel)?;
                self.remember_pdf(pinned);
                self.summary()
            }
            "highlight" => {
                if self.client.is_some() {
                    return Err("请由协作主持人添加高亮".into());
                }
                doc.highlight(local, page, arg("query")?, cancel)?;
                self.remember_pdf(pinned);
                self.summary()
            }
            "render" | "png" => {
                bpdf_core::cancelled(cancel)?;
                let key=(self.id.clone(),local,page);
                let path=if let Some(file)=self.previews.get(&key) {file} else {
                    let file=Arc::new(doc.render_file(local,page,1.75,cancel)?);
                    let size=fs::metadata(&**file).map_err(|_|"Cannot read preview")?.len();
                    if size==0 || size>48<<20 {return Err("Invalid preview size".into())}
                    self.previews.put(key,file.clone(),size as usize);
                    file
                };
                if command == "png" {
                    return self.publish(&path, "png", vec![], cancel);
                }
                Ok(json!({"path":&**path}))
            }
            "find" => match doc.search(
                local,
                page,
                q["backward"] == true,
                &bpdf_core::search::Query::new(arg("query")?, q["fuzzy"] == true)?,
                cancel,
            )? {
                Some((index, line)) => Ok(json!({"page":index,"match":line})),
                None => Ok(json!({"page":null})),
            },
            "text" => Ok(json!({"text":doc.text(local,page,cancel)?})),
            "fields" => Ok(json!({"fields":doc.fields(local,page,cancel)?})),
            "widget" => {
                doc.widget(
                    local,
                    page,
                    q["widget"].as_u64().ok_or("Select field")?,
                    arg("value")?,
                    cancel,
                )?;
                self.remember_pdf(pinned);
                self.summary()
            }
            "merge" => {
                let out = doc.merge(local, Path::new(arg("path")?), cancel)?;
                self.publish(
                    &out,
                    "pdf",
                    vec!["追加文档的表单和批注将压平，仅保留显示外观。".into()],
                    cancel,
                )
            }
            "marks" => Ok(json!({"pages":doc.marks(local,cancel)?})),
            "host" => {
                if self.client.is_some() {
                    return Err("Leave current room first".into());
                }
                let ip: std::net::IpAddr = arg("ip")?
                    .parse()
                    .map_err(|_| "Enter a private IP address")?;
                use crate::lan::SharedDocument;
                doc.capture(None)?;
                let room = Host::listen(doc, (ip, 0).into())?;
                let code = room.invitation.clone();
                self.pdf_undo.clear();
                self.pdf_redo.clear();
                self.host = Some(room);
                Ok(json!({"code":code}))
            }
            "note" => {
                doc.note(local, page, arg("text")?, [32., 32.], cancel)?;
                self.remember_pdf(pinned);
                self.summary()
            }
            "save" => if let Some(source)=self.office_excerpt.clone(){
                self.publish_office_pdf(&doc,source,self.source_warnings.clone(),cancel)
            }else{ self.publish(&pinned,"pdf",vec![],cancel) },
            "export" => {
                let kind = arg("kind")?;
                if kind == "split" {
                    let out = doc.split(local, cancel)?;
                    return self.publish(&out, "zip", vec![], cancel);
                }
                if let Some(ext) = kind.strip_prefix("to_") {
                    let mut report=Vec::new();
                    let (file, warnings) = doc.reconstruct_checked(
                        local,
                        kind,
                        q["language"].as_str().unwrap_or("auto"),
                        cancel,&mut report
                    )?;
                    let mut data=self.publish(&file, ext, warnings, cancel)?;
                    data["review"]=json!(report);
                    return Ok(data);
                }
                if kind=="batch_images" {
                    let ids:Vec<u32>=serde_json::from_value(q["order"].clone()).map_err(|_|"请选择页面")?;
                    if ids.is_empty() || ids.len()>doc.info().1 as usize || ids.iter().copied().collect::<std::collections::HashSet<_>>().len()!=ids.len(){return Err("请选择不重复的页面".into())}
                    let file=tempfile::NamedTempFile::new_in(self.files.path()).map_err(|_|"存储不足")?;
                    let mut zip=zip::ZipWriter::new(file);
                    let mut total=0;
                    use std::io::Write;
                    for (i,id) in ids.into_iter().enumerate(){
                        let data=doc.render(local,id.checked_sub(1).ok_or("无效页码")?,2.,cancel)?;
                        total+=data.len();
                        if total>1024<<20{return Err("批量图片超过 1 GiB".into())}
                        zip.start_file(format!("{:05}-page-{id}.png",i+1),zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).map_err(|_|"无法打包")?;
                        zip.write_all(&data).map_err(|_|"存储不足")?;
                    }
                    let out=zip.finish().map_err(|_|"无法保存图片")?;
                    return self.publish(out.path(),"zip",vec![],cancel)
                }
                let presets=["compress","light","balanced","strong","tiny"];
                if let Some(limit)=presets.iter().position(|k|*k==kind) {
                    let target=q["targetBytes"].as_u64().unwrap_or(0);
                    let before=fs::metadata(&*pinned).map_err(|_|"无法读取文件")?.len();
                    let mut size=before;
                    let mut chosen=None;
                    let mut level=kind;
                    for &candidate in &presets[if target==0{limit}else{0}..=limit] {
                        if target>0 && size<=target {break;}
                        let output=doc.configured(local,page,candidate,q,cancel)?;
                        let bytes=fs::metadata(&output).map_err(|_|"输出不可用")?.len();
                        if bytes<size {chosen=Some(output);level=candidate;size=bytes;}
                    }
                    let mut warnings=vec![];
                    if chosen.is_none(){warnings.push("保留原文件画质与大小。".into());level="compress";}
                    if target>0 {warnings.push(if size<=target{"已达到目标大小。"}else{"未达到目标大小，已保留允许范围内最小的副本。"} .into());}
                    let selected=chosen.as_deref().unwrap_or(pinned.as_ref());
                    let mut result=self.publish(selected,"pdf",warnings,cancel)?;
                    if let Some(share)=self.share.as_ref(){
                        // Use a single selected page. A failed preview must not hide a verified export.
                        if doc.comparison(local,page,selected,share.path(),cancel).is_ok(){
                            result["originalImage"]=json!(share.path().join("before.png"));
                            result["resultImage"]=json!(share.path().join("after.png"));
                        }else{if let Some(list)=result["warnings"].as_array_mut(){list.push(json!("当前页面无法生成对比图，请打开副本检查。"))}}
                    }
                    bpdf_core::cancelled(cancel)?;
                    result["before"]=json!(before);
                    result["compression"]=json!(level);
                    result["targetBytes"]=json!(target);
                    result["met"]=json!(target==0 || size<=target);
                    return Ok(result);
                }
                let out = if kind == "protect" {
                    doc.protect(local, arg("password")?, cancel)?
                } else {
                    doc.configured(local, page, kind, q, cancel)?
                };
                let mut warnings = vec![];
                if kind == "pdfa" {
                    warnings.push(
                        "归档副本已压平交互内容。正式归档前请用 veraPDF 核验 PDF/A-2b。".into(),
                    )
                }
                if matches!(kind, "gray" | "raster") {
                    warnings.push("输出采用位图，文字将无法选择。".into())
                }
                self.publish(&out, "pdf", warnings, cancel)
            }
            _ => Err("Unsupported action".into()),
        }
    }
}
static CURRENT: Mutex<Option<(String, Cancel)>> = Mutex::new(None);
static WORKSPACE: OnceLock<Mutex<Option<Workspace>>> = OnceLock::new();
fn execute(q: Value) -> Answer {
    if q["op"]=="typing" {
        let root=q["recoveryRoot"].as_str().ok_or("Missing recovery root")?;
        return crate::typing::run(Path::new(root),q["source"].as_str().unwrap_or(""),&q)
    }
    let id = q["requestId"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("Missing request ID")?;
    let mut slot = WORKSPACE
        .get_or_init(|| Mutex::new(None))
        .try_lock()
        .ok_or("Busy")?;
    if slot.is_none() {
        *slot = Some(Workspace::new()?)
    }
    let cancel = fresh_cancel();
    *CURRENT.lock() = Some((id.into(), cancel.clone()));
    let result = slot.as_mut().unwrap().dispatch(&q, &cancel);
    CURRENT.lock().take();
    result
}
#[no_mangle]
pub unsafe extern "C" fn bpdf_cancel(id: *const c_char) {
    if id.is_null() {
        return;
    }
    if let Some((active, c)) = &*CURRENT.lock() {
        if active.as_bytes() == CStr::from_ptr(id).to_bytes() {
            c.store(true, Ordering::Release)
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn bpdf_request(input: *const c_char) -> *mut c_char {
    let result = std::panic::catch_unwind(|| {
        if input.is_null() {
            return Err("Invalid request".into());
        }
        let bytes = CStr::from_ptr(input).to_bytes();
        if bytes.len() > 262144 {
            return Err("Request too large".into());
        }
        execute(serde_json::from_slice(bytes).map_err(|_| "Invalid request")?)
    })
    .unwrap_or_else(|_| Err("Operation interrupted".into()));
    let body = result.unwrap_or_else(|e| json!({"error":e}));
    CString::new(body.to_string()).unwrap().into_raw()
}
#[no_mangle]
pub unsafe extern "C" fn bpdf_free(p: *mut c_char) {
    if !p.is_null() {
        drop(CString::from_raw(p))
    }
}

#[cfg(test)]
mod interaction_tests {
    use super::*;

    #[test]
    fn quick_cell_edits_keep_identifiers_and_use_the_filtered_view() -> Result<(), String> {
        let mut work = Workspace::new()?;
        let cancel = fresh_cancel();
        let mut doc = work.run(&json!({"op":"create","format":"xlsx"}), &cancel)?;
        for (text, kind) in [
            ("00123", "text"),
            ("1234567890123456", "text"),
            ("214.5", "number"),
            ("=SUM(B1:B3)", "formula"),
            ("Label", "text"),
        ] {
            doc = work.run(&json!({
                "op":"edit","documentId":doc["documentId"],"revision":doc["revision"],
                "kind":"auto","style":{},"text":text,"id":0
            }), &cancel)?;
            assert_eq!(doc["items"][0]["text"], text);
            assert_eq!(doc["items"][0]["kind"], kind);
        }
        let filtered = work.run(&json!({
            "op":"undo","documentId":doc["documentId"],"revision":doc["revision"],
            "query":"Label"
        }), &cancel)?;
        assert_eq!(filtered["total"], 0);
        let restored = work.run(&json!({
            "op":"redo","documentId":doc["documentId"],"revision":filtered["revision"],
            "query":"Label"
        }), &cancel)?;
        assert_eq!(restored["items"][0]["text"], "Label");
        Ok(())
    }

    #[test]
    fn secondary_conversion_preserves_revision_and_undo() -> Result<(), String> {
        let mut work = Workspace::new()?;
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("input.txt");
        fs::write(&file, "Test document").unwrap();
        let cancel = fresh_cancel();
        let open = work.run(&json!({"op":"open","path":file,"convert":true}), &cancel)?;
        let id = &open["documentId"];
        let changed = work.run(&json!({
            "op":"note","documentId":id,"revision":open["revision"],"text":"test"
        }), &cancel)?;
        let mut convert = json!({
            "op":"convert_input","documentId":id,"revision":open["revision"],
            "kind":"file_pdf","path":file
        });
        assert!(work.run(&convert, &cancel).is_err());
        convert["revision"] = changed["revision"].clone();
        let output = work.run(&convert, &cancel)?;
        let pdf = Document::import(Path::new(output["path"].as_str().unwrap()), "", temp.path())?;
        assert_eq!(pdf.info().1, 1);
        assert_eq!(work.summary()?, changed);
        assert_eq!(work.run(&json!({
            "op":"undo","documentId":id,"revision":changed["revision"]
        }), &cancel)?["canRedo"], true);
        Ok(())
    }
}

#[cfg(test)]
mod scan_tests {
    use super::*;
    fn photo(dir:&Path, paper:bool) {
        let mut rgb=b"P6\n900 1100\n255\n".to_vec();
        for y in 0..1100 {
            for x in 0..900 {
                let on_page=x>125-y/18 && x<750+y/28 && y>100+x/30 && y<990-x/20;
                let print=x>185 && x<720 && y>205 && y<890 && (y%60<4 || x%108<3);
                let c=if print {22} else if !paper {255} else if on_page {(190+x/16) as u8} else {48};
                rgb.extend_from_slice(&[c,c,c]);
            }
        }
        fs::write(dir.join("source.jpg"),rgb).unwrap();
    }

    #[test]
    fn new_office_checkpoint_precedes_first_keystroke() {
        let dir=tempfile::tempdir().unwrap();
        for format in ["docx","xlsx"] {
            let mut first=Workspace::new().unwrap();
            let created=first.dispatch(&json!({"op":"create","format":format,"recoveryRoot":dir.path()}),&fresh_cancel()).unwrap();
            let session=created["documentId"].as_str().unwrap();
            drop(first);
            let mut next=Workspace::new().unwrap();
            let resumed=next.dispatch(&json!({"op":"recover","key":format!("{session}.{format}"),"recoveryRoot":dir.path()}),&fresh_cancel()).unwrap();
            assert_eq!(created["documentId"],resumed["documentId"]);
            assert_eq!(created["items"],resumed["items"]);
        }
    }
    #[test]
    fn edge_confidence_filters_and_invalid_corners() {
        let root=tempfile::tempdir().unwrap();
        let dir=root.path();
        let cancel=fresh_cancel();
        let mut q=json!({"source":dir.join("source.jpg"),"dest":dir.join("preview.jpg"),"auto":true,"filter":1});
        for paper in [false,true] {
            photo(dir,paper);
            let result=crate::scanner::page(&q,&cancel).unwrap();
            assert_eq!(result["cropped"],paper,"{result}");
        }
        q["corners"]=json!([0.1,0.1,0.8,0.1,0.85,0.86,0.08,0.89]);
        for mode in 0..5 {
            q["filter"]=json!(mode);
            assert_eq!(crate::scanner::page(&q,&cancel).unwrap()["cropped"],true);
            assert!(fs::read(dir.join("preview.jpg")).unwrap().starts_with(&[255,216]));
        }
        q["turns"]=json!(1);
        assert_eq!(crate::scanner::page(&q,&cancel).unwrap()["cropped"],true);
        q["corners"]=json!([0,0,1,1,0,1,1,0]);
        assert!(crate::scanner::page(&q,&cancel).is_err());
    }
    #[test]
    fn multi_scan_grid_export_and_compress() -> Result<(),String> {
        let mut state=Workspace::new()?;
        let root=tempfile::tempdir().unwrap();
        let dir=root.path();
        photo(dir,true);
        let cancel=fresh_cancel();
        let src=dir.join("source.jpg");
        let dest=dir.join("final.jpg");
        state.run(&json!({"op":"scan_page","source":src,"dest":dest,"filter":1,"auto":true}),&cancel)?;
        let doc=state.run(&json!({"op":"scan_finish","files":[dest,dest,dest]}),&cancel)?;
        assert_eq!(doc["pages"],3);
        let mut q=json!({"op":"page_grid","page":0,"revision":doc["revision"],"documentId":doc["documentId"]});
        let mut preview=q.clone();
        preview["op"]=json!("render");
        let first=state.dispatch(&preview,&cancel)?["path"].clone();
        assert_eq!(state.dispatch(&preview,&cancel)?["path"],first);
        let storage=json!({"op":"storage","recoveryRoot":dir.join("recovery")});
        assert!(state.dispatch(&storage,&cancel)?["cacheBytes"].as_u64().unwrap()>0);
        assert_eq!(state.dispatch(&json!({"op":"storage","clearCache":true}),&cancel)?["cacheBytes"],0);
        assert!(!Path::new(first.as_str().unwrap()).exists());
        preview["op"]=json!("print");
        let job=state.dispatch(&preview,&cancel)?;
        assert_eq!(job["pages"],3);
        let mut range=json!({"op":"printRange","printId":job["printId"],"order":[1,3]});
        let result=state.dispatch(&range,&cancel)?;
        let subset=Path::new(result["path"].as_str().unwrap());
        assert_eq!(Document::import(subset,"",dir)?.info().1,2);
        range["order"]=json!([4]);
        assert!(state.dispatch(&range,&cancel).is_err());
        state.dispatch(&json!({"op":"finishPrint","printId":job["printId"]}),&cancel)?;
        assert!(!subset.exists());
        assert!(state.dispatch(&range,&cancel).is_err());
        let grid=state.run(&q,&cancel)?;
        assert_eq!(grid["images"].as_array().unwrap().len(),3);
        assert!(!grid["images"][0].as_str().unwrap().is_empty());
        q["op"]=json!("export");
        q["order"]=json!([3,1]);
        for (kind,n) in [("batch_extract",2),("batch_delete",1),("batch_rotate",3),("batch_images",2)] {
            q["kind"]=json!(kind);
            let r=state.run(&q,&cancel)?;
            let path=Path::new(r["path"].as_str().unwrap());
            if kind=="batch_images" {
                let zip=zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
                assert_eq!(zip.len(),n);
            }else{ assert_eq!(Document::import(path,"",dir)?.info().1 as usize,n); }
            q["order"]=json!([1,1]);
            assert!(state.run(&q,&cancel).is_err(),"{kind}");
            q["order"]=json!([3,1]);
        }
        q["kind"]=json!("balanced");
        for target in [1,10000000] {
            q["targetBytes"]=json!(target);
            let r=state.run(&q,&cancel)?;
            assert_eq!(r["met"],target>1);
            assert!(r["bytes"].as_u64()<=r["before"].as_u64());
            assert!(Path::new(r["resultImage"].as_str().unwrap()).is_file());
        }
        Ok(())
    }
}
