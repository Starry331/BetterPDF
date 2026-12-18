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
    pdf: Option<Arc<Document>>,
    host: Option<Host>,
    client: Option<Client>,
    files: TempDir,
    office: Option<TempPath>,
    revision: u64,
    id: String,
    share: Option<TempDir>,
}
impl Workspace {
    fn new() -> Result<Self, String> {
        Ok(Self {
            pdf: None,
            host: None,
            client: None,
            office: None,
            revision: 0,
            id: String::new(),
            files: tempfile::tempdir().map_err(|_| "Cannot create workspace")?,
            share: None,
        })
    }
    fn reset(&mut self) {
        self.host = None;
        if let Some(client) = self.client.take() {
            client.connections.close()
        }
        self.pdf = None;
        self.office = None;
        self.revision = 0;
        self.id = uuid::Uuid::new_v4().to_string();
    }
    fn summary(&self) -> Answer {
        if let Some(path) = &self.office {
            let p = office::page(path, 0, "", "")?;
            return Ok(
                json!({"documentId":self.id,"revision":self.revision,"format":office::format(path),"items":p.items,"total":p.total}),
            );
        }
        let doc = self.pdf.as_ref().ok_or("Open a PDF first")?;
        let (rev, pages) = doc.info();
        let size = doc
            .copy(rev)
            .ok()
            .and_then(|file| fs::metadata(&*file).ok())
            .map(|m| m.len());
        Ok(
            json!({"documentId":self.id,"revision":self.client.as_ref().and_then(|c|c.revision).unwrap_or(rev),"pages":pages,"bytes":size,"format":"pdf","guest":self.client.is_some(),"hosting":self.host.is_some()}),
        )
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
        let pdf = Document::import(&file, "", self.files.path())?;
        bpdf_core::cancelled(cancel)?;
        client.accepted(s.revision);
        Ok(Some(Arc::new(pdf)))
    }
    fn run(&mut self, q: &Value, cancel: &Cancel) -> Answer {
        let arg = |k: &str| q[k].as_str().ok_or_else(|| format!("Missing {k}"));
        let command = arg("op")?;
        let page =
            u32::try_from(q["page"].as_u64().unwrap_or_default()).map_err(|_| "Invalid page")?;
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
                office::page(&out, 0, "", "").map_err(|_| "Invalid Office file")?;
                bpdf_core::cancelled(cancel)?;
                self.reset();
                self.office = Some(out);
            } else {
                let doc = if ext == "pdf" {
                    Document::import(src, q["password"].as_str().unwrap_or(""), self.files.path())?
                } else {
                    crate::engine::import(src, self.files.path(), cancel)?
                };
                bpdf_core::cancelled(cancel)?;
                self.reset();
                self.pdf = Some(Arc::new(doc));
            }
            return self.summary();
        }
        if command == "join" {
            let mut c = Client::new(arg("code")?.trim())?;
            let pdf = self
                .exchange(&mut c, None, cancel)?
                .ok_or("Missing snapshot")?;
            self.reset();
            self.client = Some(c);
            self.pdf = Some(pdf);
            return self.summary();
        }
        if q["documentId"] != self.id {
            return Err("Document closed".into());
        }
        if command == "close" {
            self.reset();
            self.share = None;
            let _ = fs::remove_file(self.files.path().join("Preview.png"));
            return Ok(json!({}));
        }
        if command == "info" {
            return self.summary();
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
            match command {
                "save" => return self.publish(&path.to_path_buf(), &ext, vec![], cancel),
                "office_pdf" => {
                    let pdf = crate::engine::import(path, self.files.path(), cancel)?;
                    let output = pdf.copy(0)?;
                    return self.publish(
                        &output,
                        "pdf",
                        vec!["按内容重排，公式显示为表达式。请核对分页、图片和图表。".into()],
                        cancel,
                    );
                }
                "list" => {
                    return Ok(json!(office::page(
                        path,
                        q["offset"].as_u64().unwrap_or(0) as usize,
                        "",
                        ""
                    )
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
                        .filter(|n| *n < 100000)
                        .ok_or("Invalid item")? as usize;
                    office::edit(path, &new, id, arg("text")?, arg("kind")?, &json!({}))
                        .map_err(|_| "Cannot edit this item")?;
                    office::page(&new, 0, "", "").map_err(|_| "Cannot reopen edited file")?;
                    bpdf_core::cancelled(cancel)?;
                    self.office = Some(new);
                    self.revision += 1;
                    return self.summary();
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
        match command {
            "render" | "png" => {
                let bytes = doc.render(local, page, 1.75, cancel)?;
                let path = self.files.path().join("Preview.png");
                fs::write(&path, bytes).map_err(|_| "Cannot save preview")?;
                if command == "png" {
                    return self.publish(&path, "png", vec![], cancel);
                }
                Ok(json!({"path":path}))
            }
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
                self.host = Some(room);
                Ok(json!({"code":code}))
            }
            "note" => {
                doc.note(local, page, arg("text")?, [32., 32.], cancel)?;
                self.summary()
            }
            "save" => self.publish(&pinned, "pdf", vec![], cancel),
            "export" => {
                let kind = arg("kind")?;
                if kind == "split" {
                    let out = doc.split(local, cancel)?;
                    return self.publish(&out, "zip", vec![], cancel);
                }
                if let Some(ext) = kind.strip_prefix("to_") {
                    let (file, warnings) = doc.reconstruct_with_language(
                        local,
                        kind,
                        q["language"].as_str().unwrap_or("auto"),
                        cancel,
                    )?;
                    return self.publish(&file, ext, warnings, cancel);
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
                if matches!(kind, "compress" | "light" | "balanced" | "strong" | "tiny") {
                    let before = fs::metadata(&*pinned)
                        .map_err(|_| "Input unavailable")?
                        .len();
                    let after = fs::metadata(&out).map_err(|_| "Output unavailable")?.len();
                    let selected = if after >= before {
                        warnings.push("这一档无法进一步缩小，已保留原件画质。".into());
                        &**pinned
                    } else {
                        out.as_ref()
                    };
                    let mut result = self.publish(selected, "pdf", warnings, cancel)?;
                    result["before"] = json!(before);
                    result["compression"] = json!(kind);
                    return Ok(result);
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
    let result = slot.as_mut().unwrap().run(&q, &cancel);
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
