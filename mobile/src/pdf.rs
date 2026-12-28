//! A document owns private versions. Never write to the selected file.
mod ocr;
mod search;
use bpdf_core::{cancelled, Cancel};
use parking_lot::Mutex;
use serde_json::Value;
use std::{
    ffi::{c_char, CString},
    fs,
    path::Path,
    sync::Arc,
};
use tempfile::{Builder, TempDir, TempPath};

unsafe extern "C" {
    fn bpdf_page_op(
        input: *const c_char,
        password: *const c_char,
        op: i32,
        index: i32,
        output: *const c_char,
        note: *const c_char,
        x: f32,
        y: f32,
        stop: *const std::sync::atomic::AtomicBool,
        scratch: *const c_char,
    ) -> i32;
    fn bpdf_render(
        input: *const c_char,
        password: *const c_char,
        index: i32,
        scale: f32,
        output: *const c_char,
        error: *mut c_char,
        len: usize,
    ) -> i32;
}
#[derive(Copy, Clone)]
#[repr(i32)]
enum Op {
    Count,
    Text,
    Rotate,
    Extract,
    Flatten,
    Note,
    Repair,
    Delete,
    Unlock,
    Layout,
    Compress,
    Protect,
    Crop,
    Reverse,
    Merge,
    Gray,
    Raster,
    Widget,
    Fields,
    Resize,
    Reorder,
    Stamp,
    Unstamp,
    Marks,
    Searchable = 25, // 24 was the old one-page TSV interface.
    Archive,
    Highlight,
    Objects,
    EditLine,
    EditImage,
    BlankPage,
    PageNumbers,
    ClearReviews,
}
fn path(p: &Path) -> Result<CString, String> {
    CString::new(p.to_str().ok_or("Invalid file name")?).map_err(|_| "Invalid path".into())
}
fn run(
    source: &Path,
    password: &CString,
    op: Op,
    page: u32,
    output: &Path,
    note: &str,
    position: [f32; 2],
    stop: Option<&Cancel>,
) -> Result<u32, String> {
    let input = path(source)?;
    let dest = path(output)?;
    if note.len()
        > if matches!(op, Op::Reorder) {
            128 * 1024
        } else {
            16384
        }
    {
        return Err("Note too large".into());
    }
    let note = CString::new(note).map_err(|_| "Invalid note")?;
    let index = i32::try_from(page).map_err(|_| "Invalid page")?;
    let _guard = matches!(op, Op::Searchable)
        .then(|| ocr::acquire(stop))
        .transpose()?;
    if let Some(stop) = stop {
        cancelled(stop)?;
    }
    let scratch = if matches!(op, Op::Searchable) {
        Some(temporary(
            output.parent().ok_or("Missing OCR workspace")?,
            ".pdf",
        )?)
    } else {
        None
    };
    let scratch_name = scratch.as_deref().map(path).transpose()?;
    let n = unsafe {
        bpdf_page_op(
            input.as_ptr(),
            password.as_ptr(),
            op as i32,
            index,
            dest.as_ptr(),
            note.as_ptr(),
            position[0],
            position[1],
            stop.map_or(std::ptr::null(), Arc::as_ptr),
            scratch_name
                .as_ref()
                .map_or(std::ptr::null(), |s| s.as_ptr()),
        )
    };
    match n {
        -7 => Err("未找到可移除的便签或高亮".into()),
        -2 => Err("PASSWORD_REQUIRED".into()),
        -3 => Err("本页未找到对应文字".into()),
        -5 => Err("内容超出页面，请缩小字号或调整图片位置".into()),
        -6 => Err("无法安全分离此对象，原件未修改".into()),
        -4 => Err("匹配的文字已有高亮".into()),
        1..=20000 => Ok(n as u32),
        _ => Err("Cannot process this PDF or page".into()),
    }
}
fn count(p: &Path, pw: &CString) -> Result<u32, String> {
    run(p, pw, Op::Count, 0, Path::new(""), "", [0.; 2], None)
}
fn temporary(dir: &Path, suffix: &str) -> Result<TempPath, String> {
    Builder::new()
        .suffix(suffix)
        .tempfile_in(dir)
        .map(|f| f.into_temp_path())
        .map_err(|_| "Cannot create local version".into())
}
use bpdf_core::cache::Recent;
struct State {
    journal: Option<(std::path::PathBuf, String)>,
    text: search::PageText,
    rendered: Recent<(u32, u32), Arc<[u8]>>,
    objects: Recent<u32, Arc<serde_json::Value>>,
    // Only this document and revision. Store validated TSV, never pixels or files.
    recognized: Recent<(u32, &'static str, u64), Arc<str>>,
    file: Arc<TempPath>,
    revision: u64,
    pages: u32,
}
pub struct Document {
    name: String,
    password: CString,
    state: Mutex<State>,
    folder: TempDir,
}
impl Document {
    pub(crate) fn cache_bytes(&self, clear: bool) -> usize {
        let mut state = self.state.lock();
        if clear {
            state.text.clear();
            state.rendered.clear();
            state.recognized.clear();
            state.objects.clear();
        }
        state.text.bytes() + state.rendered.bytes() + state.recognized.bytes() + state.objects.bytes()
    }
    pub fn import(source: &Path, password: &str, cache: &Path) -> Result<Self, String> {
        let meta = fs::symlink_metadata(source).map_err(|_| "Source unavailable")?;
        if !meta.is_file() || meta.len() > 2 * 1024 * 1024 * 1024 {
            return Err("Select a regular PDF up to 2 GiB".into());
        }
        let folder = tempfile::tempdir_in(cache).map_err(|_| "Cannot open workspace")?;
        let file = temporary(folder.path(), ".pdf")?;
        if fs::copy(source, &file).map_err(|_| "Cannot import PDF")? != meta.len() {
            return Err("Source changed".into());
        }
        Self::from_private_file(file, folder, password, source)
    }
    #[cfg(feature = "lan")]
    pub(crate) fn received(file: TempPath, cache: &Path) -> Result<Self, String> {
        let folder = tempfile::tempdir_in(cache).map_err(|_| "Cannot open workspace")?;
        Self::from_private_file(file, folder, "", Path::new("Shared.pdf"))
    }
    fn from_private_file(
        file: TempPath,
        folder: TempDir,
        password: &str,
        source: &Path,
    ) -> Result<Self, String> {
        let password = CString::new(password).map_err(|_| "Invalid password")?;
        let pages = count(&file, &password)?;
        let name = source
            .file_name()
            .and_then(|v| v.to_str())
            .unwrap_or("Document.pdf")
            .to_string();
        Ok(Self {
            name,
            password,
            state: Mutex::new(State {
                journal: None,
                text: search::PageText::default(),
                rendered: Recent::new(16 << 20, 6),
                objects: Recent::new(2 << 20, 2),
                recognized: Recent::new(2 << 20, 128),
                file: Arc::new(file),
                revision: 0,
                pages,
            }),
            folder,
        })
    }
    pub(crate) fn journal(&self, root: &Path, id: &str) {
        self.state.lock().journal = Some((root.to_path_buf(), format!("{id}.pdf")));
    }
    pub(crate) fn detach(&self) {
        self.state.lock().journal = None;
    }
    pub fn info(&self) -> (u64, u32) {
        let s = self.state.lock();
        (s.revision, s.pages)
    }
    fn pin(&self, revision: u64, page: u32) -> Result<Arc<TempPath>, String> {
        let s = self.state.lock();
        if s.revision != revision {
            return Err("COLLAB_CONFLICT: document changed".into());
        }
        if page >= s.pages {
            return Err("Page out of range".into());
        }
        Ok(s.file.clone())
    }
    pub(crate) fn comparison(&self,rev:u64,page:u32,output:&Path,dir:&Path,cancel:&Cancel)->Result<(),String>{
        let source=self.pin(rev,page)?;
        for (src,name) in [(source.as_ref().as_ref(),"before.png"),(output,"after.png")] {
            cancelled(cancel)?;
            let mut message=[0;256];
            if unsafe{bpdf_render(path(src)?.as_ptr(),self.password.as_ptr(),page as i32,1.9,
                path(&dir.join(name))?.as_ptr(),message.as_mut_ptr(),message.len())}!=0{
                return Err("无法生成对比图".into())
            }
        }
        Ok(())
    }
    // Native shells decode from disk. Hand them the original checked render
    // instead of loading it into a Vec and immediately writing a second PNG.
    pub(crate) fn render_file(&self, revision:u64,page:u32,scale:f32,cancel:&Cancel)->Result<TempPath,String>{
        cancelled(cancel)?;
        let file = self.pin(revision,page)?;
        let out = temporary(self.folder.path(), ".png")?;
        let input = path(&file)?;
        let output = path(&out)?;
        let mut message = [0; 256];
        let status = unsafe {
            bpdf_render(
                input.as_ptr(),
                self.password.as_ptr(),
                page as i32,
                scale,
                output.as_ptr(),
                message.as_mut_ptr(),
                message.len(),
            )
        };
        if status != 0 {
            return Err("Cannot render page at this scale".into());
        }
        cancelled(cancel)?;
        self.pin(revision, page)?;
        Ok(out)
    }
    pub fn render(
        &self,
        revision: u64,
        page: u32,
        scale: f32,
        cancel: &Cancel,
    ) -> Result<Arc<[u8]>, String> {
        cancelled(cancel)?;
        self.pin(revision, page)?;
        let key = (page, scale.to_bits());
        {
            let mut state = self.state.lock();
            if state.revision == revision {
                if let Some(data) = state.rendered.get(&key) {
                    return Ok(data);
                }
            }
        }
        let out=self.render_file(revision,page,scale,cancel)?;
        let data: Arc<[u8]> = fs::read(out).map_err(|_| "Cannot read rendered image")?.into();
        cancelled(cancel)?;
        let mut state = self.state.lock();
        if state.revision != revision {
            return Err("Document changed".into());
        }
        state.rendered.put(key, data.clone(), data.len());
        Ok(data)
    }
    pub fn text(&self, revision: u64, page: u32, cancel: &Cancel) -> Result<String, String> {
        cancelled(cancel)?;
        let file = self.pin(revision, page)?;
        let key = page;
        {
            let state = self.state.lock();
            if state.revision == revision {
                if let Some(data) = state.text.get(&key) {
                    return Ok(data.to_string());
                }
            }
        }
        let out = temporary(self.folder.path(), ".txt")?;
        run(
            &file,
            &self.password,
            Op::Text,
            page,
            &out,
            "",
            [0.; 2],
            Some(cancel),
        )?;
        cancelled(cancel)?;
        self.pin(revision, page)?;
        let data = fs::read_to_string(out).map_err(|_| "Cannot read text")?;
        cancelled(cancel)?;
        let mut state = self.state.lock();
        if state.revision != revision {
            return Err("Document changed".into());
        }
        state.text.put(key, Arc::from(data.as_str()));
        Ok(data)
    }
    fn transformed(
        &self,
        revision: u64,
        page: u32,
        op: Op,
        note: &str,
        xy: [f32; 2],
        cancel: &Cancel,
    ) -> Result<(TempPath, u32), String> {
        cancelled(cancel)?;
        let file = self.pin(revision, page)?;
        let out = temporary(self.folder.path(), ".pdf")?;
        let result = run(
            &file,
            &self.password,
            op,
            page,
            &out,
            note,
            xy,
            Some(cancel),
        );
        cancelled(cancel)?;
        let pages = result?;
        cancelled(cancel)?;
        let empty = CString::default();
        let new_password = CString::new(note).map_err(|_| "Invalid password")?;
        let check = match op {
            Op::Unlock => &empty,
            Op::Protect => &new_password,
            _ => &self.password,
        };
        if matches!(op, Op::Protect) && count(&out, &empty).is_ok() {
            return Err("Encryption verification failed".into());
        }
        if count(&out, check)? != pages {
            return Err("Verification failed".into());
        }
        cancelled(cancel)?;
        self.pin(revision, page)?;
        Ok((out, pages))
    }
    pub fn export(
        &self,
        revision: u64,
        page: u32,
        kind: &str,
        cancel: &Cancel,
    ) -> Result<TempPath, String> {
        let op = match kind {
            "compress" | "light" | "balanced" | "strong" | "tiny" => Op::Compress,
            "crop" => Op::Crop,
            "blank_page" => Op::BlankPage,
            "page_numbers" => Op::PageNumbers,
            "clear_reviews" => Op::ClearReviews,
            "reverse" => Op::Reverse,
            "ocr" if self.password.as_bytes().is_empty() => Op::Searchable,
            "ocr" => return Err("请先解锁再生成可搜索 PDF".into()),
            "gray" => Op::Gray,
            "raster" => Op::Raster,
            "pdfa" if self.password.as_bytes().is_empty() => Op::Archive,
            "pdfa" => return Err("请先解锁再生成归档副本".into()),
            "rotate" => Op::Rotate,
            "extract" => Op::Extract,
            "flatten" => Op::Flatten,
            "delete" => Op::Delete,
            "repair" => Op::Repair,
            "unlock" => Op::Unlock,
            _ => return Err("Unsupported PDF operation".into()),
        };
        let level = match kind {
            "crop" => 18.,
            "rotate" => 90.,
            "light" => 1.,
            "balanced" => 2.,
            "strong" => 3.,
            "tiny" => 4.,
            _ => 0.,
        };
        self.transformed(revision, page, op, "", [level, 0.], cancel)
            .map(|v| v.0)
    }
    pub fn marks(&self, rev: u64, cancel: &Cancel) -> Result<Value, String> {
        cancelled(cancel)?;
        let file = self.pin(rev, 0)?;
        let out = temporary(self.folder.path(), ".json")?;
        let result = run(
            &file,
            &self.password,
            Op::Marks,
            0,
            &out,
            "",
            [0.; 2],
            Some(cancel),
        );
        cancelled(cancel)?;
        result?;
        self.pin(rev, 0)?;
        serde_json::from_slice(&fs::read(out).map_err(|_| "无法读取水印信息")?)
            .map_err(|_| "水印信息无效".into())
    }
    pub fn configured(
        &self,
        rev: u64,
        page: u32,
        kind: &str,
        q: &Value,
        cancel: &Cancel,
    ) -> Result<TempPath, String> {
        cancelled(cancel)?;
        self.pin(rev, page)?;
        let (op, arg, xy) = match kind {
            "ocr" if self.password.as_bytes().is_empty() => {
                let models = crate::export::scan::models(q["language"].as_str().unwrap_or("auto"))?;
                (Op::Searchable, models.to_owned(), [0.; 2])
            }
            "resize" => {
                let size = match q["size"].as_str() {
                    Some("A4") => [595., 842.],
                    Some("A5") => [420., 595.],
                    Some("Letter") => [612., 792.],
                    _ => return Err("请指定纸张尺寸".into()),
                };
                (Op::Resize, String::new(), size)
            }
            "rotate" => {
                let angle = q["angle"].as_u64().unwrap_or(90);
                if !matches!(angle, 90 | 180 | 270) {
                    return Err("旋转角度无效".into());
                }
                (Op::Rotate, String::new(), [angle as f32, 0.])
            }
            "crop" => {
                let inset = q["inset"].as_u64().unwrap_or(18);
                if !(1..=144).contains(&inset) {
                    return Err("裁剪尺寸无效".into());
                }
                (Op::Crop, String::new(), [inset as f32, 0.])
            }
            "odd" | "even" | "duplex" => {
                if kind == "even" && self.info().1 < 2 {
                    return Err("没有偶数页".into());
                }
                (Op::Reorder, kind.to_string(), [0.; 2])
            }
            "batch_extract" | "batch_delete" | "batch_rotate" => {
                let n=self.info().1;
                let mut ids:Vec<u32>=serde_json::from_value(q["order"].clone()).map_err(|_|"请选择页面")?;
                let selected:std::collections::HashSet<_>=ids.iter().copied().collect();
                if ids.is_empty() || selected.len()!=ids.len() || ids.iter().any(|v|*v<1 || *v>n){
                    return Err("请选择不重复的有效页码".into())
                }
                if kind=="batch_delete" {
                    ids=(1..=n).filter(|i|!selected.contains(i)).collect();
                    if ids.is_empty(){return Err("至少保留一页".into())}
                }
                let angle=if kind=="batch_rotate"{90.}else{0.};
                (Op::Reorder,ids.iter().map(u32::to_string).collect::<Vec<_>>().join(","),[ids.len() as f32,angle])
            }
            "reorder" => {
                let n = self.info().1;
                let order: Vec<u32> =
                    serde_json::from_value(q["order"].clone()).map_err(|_| "页码格式无效")?;
                if order.len() != n as usize
                    || order.iter().any(|p| *p == 0 || *p > n)
                    || order.iter().collect::<std::collections::HashSet<_>>().len() != order.len()
                {
                    return Err("请保留每一页，页码不可重复".into());
                }
                (
                    Op::Reorder,
                    order
                        .iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(","),
                    [0.; 2],
                )
            }
            "watermark" => {
                let text = q["text"].as_str().unwrap_or("").trim();
                let opacity = q["opacity"].as_f64().unwrap_or(0.25);
                if text.is_empty()
                    || text.chars().count() > 48
                    || text.chars().any(char::is_control)
                    || !(0.1..=0.8).contains(&opacity)
                {
                    return Err("请输入 1–48 个字符的单行水印".into());
                }
                (Op::Stamp, text.into(), [opacity as f32, 0.])
            }
            "remove_watermark" => {
                let marks = self.marks(rev, cancel)?;
                if marks.as_array().is_none_or(Vec::is_empty) || marks != q["confirmed"] {
                    return Err("请先核对独立水印的范围".into());
                }
                (Op::Unstamp, String::new(), [0.; 2])
            }
            _ => return self.export(rev, page, kind, cancel),
        };
        self.transformed(rev, page, op, &arg, xy, cancel)
            .map(|v| v.0)
    }
    pub fn merge(&self, revision: u64, source: &Path, cancel: &Cancel) -> Result<TempPath, String> {
        cancelled(cancel)?;
        let other = Self::import(source, "", self.folder.path())?;
        let file = other.copy(0)?;
        let n = self.info().1 + other.info().1;
        let (path, pages) = self.transformed(
            revision,
            0,
            Op::Merge,
            file.to_str().ok_or("Invalid file")?,
            [0.; 2],
            cancel,
        )?;
        if n != pages {
            return Err("Merge page count changed".into());
        }
        Ok(path)
    }
    pub fn split(&self, revision: u64, cancel: &Cancel) -> Result<TempPath, String> {
        let pages = self.info().1;
        let out = temporary(self.folder.path(), ".zip")?;
        let file = fs::File::create(&out).map_err(|_| "Cannot create archive")?;
        let mut zip = zip::ZipWriter::new(file);
        let mut bytes = 0;
        for page in 0..pages {
            let p = self.export(revision, page, "extract", cancel)?;
            let mut input = fs::File::open(&p).map_err(|_| "Cannot read split page")?;
            bytes += input.metadata().map_err(|_| "Cannot inspect page")?.len();
            if bytes > 1024 * 1024 * 1024 {
                return Err("Split exceeds 1 GiB".into());
            }
            zip.start_file(
                format!("Page-{:05}.pdf", page + 1),
                zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Stored),
            )
            .map_err(|_| "Archive error")?;
            std::io::copy(&mut input, &mut zip).map_err(|_| "Cannot save split page")?;
        }
        zip.finish()
            .map_err(|_| "Cannot finish archive")?
            .sync_all()
            .map_err(|_| "Cannot save archive")?;
        cancelled(cancel)?;
        self.pin(revision, 0)?;
        Ok(out)
    }
    pub fn fields(&self, rev: u64, page: u32, cancel: &Cancel) -> Result<Value, String> {
        cancelled(cancel)?;
        let file = self.pin(rev, page)?;
        let out = temporary(self.folder.path(), ".json")?;
        run(
            &file,
            &self.password,
            Op::Fields,
            page,
            &out,
            "",
            [0.; 2],
            Some(cancel),
        )?;
        cancelled(cancel)?;
        self.pin(rev, page)?;
        serde_json::from_slice(&fs::read(out).map_err(|_| "Cannot read fields")?)
            .map_err(|_| "Invalid fields".into())
    }
    pub fn widget(
        &self,
        rev: u64,
        page: u32,
        id: u64,
        value: &str,
        cancel: &Cancel,
    ) -> Result<u64, String> {
        if id >= 1024 {
            return Err("Invalid widget".into());
        }
        let (out, pages) =
            self.transformed(rev, page, Op::Widget, value, [id as f32, 0.], cancel)?;
        self.commit(rev, out, pages, cancel)
    }
    pub fn protect(
        &self,
        revision: u64,
        password: &str,
        cancel: &Cancel,
    ) -> Result<TempPath, String> {
        if password.is_empty() || password.len() > 126 {
            return Err("Use 1 to 126 password bytes".into());
        }
        self.transformed(revision, 0, Op::Protect, password, [0.; 2], cancel)
            .map(|v| v.0)
    }
    pub fn reconstruct(
        &self,
        rev: u64,
        kind: &str,
        cancel: &Cancel,
    ) -> Result<(TempPath, Vec<String>), String> {
        self.reconstruct_with_language(rev, kind, "auto", cancel)
    }
    pub fn reconstruct_with_language(
        &self,
        rev: u64,
        kind: &str,
        language: &str,
        cancel: &Cancel,
    ) -> Result<(TempPath, Vec<String>), String> {
        self.reconstruct_checked(rev,kind,language,cancel,&mut Vec::new())
    }
    pub(crate) fn reconstruct_checked(&self,rev:u64,kind:&str,language:&str,cancel:&Cancel,report:&mut Vec<serde_json::Value>)->Result<(TempPath,Vec<String>),String>{
        let models = crate::export::scan::models(language)?;
        let suffix = match kind {
            "to_docx" => ".docx",
            "to_pptx" => ".pptx",
            "to_xlsx" => ".xlsx",
            "to_md" => ".md",
            "to_epub" => ".epub",
            "to_txt" => ".txt",
            _ => return Err("Unsupported export".into()),
        };
        let mut pages = vec![];
        let mut bytes = 0;
        let include_images = !matches!(kind, "to_txt" | "to_xlsx");
        let assets = tempfile::tempdir_in(self.folder.path())
            .map_err(|_| "Cannot create temporary folder")?;
        let mut image_bytes = 0u64;
        let mut session = None;
        let file = self.pin(rev, 0)?;
        for index in 0..self.info().1 {
            cancelled(cancel)?;
            self.pin(rev, index)?;
            let out = assets.path().join(format!("page-{index}.json"));
            run(
                &file,
                &self.password,
                Op::Layout,
                index,
                &out,
                "",
                [if include_images { 1. } else { 0. }, 0.],
                Some(cancel),
            )?;
            let data = fs::read(&out).map_err(|_| "Layout unavailable")?;
            bytes += data.len();
            if bytes > 8 * 1024 * 1024 {
                return Err("请拆分后分批转换".into());
            }
            let v: Value = serde_json::from_slice(&data).map_err(|_| "Invalid layout")?;
            let mut lines = vec![];
            let mut images = vec![];
            for (block, b) in v[2]["blocks"]
                .as_array()
                .ok_or("Missing blocks")?
                .iter()
                .enumerate()
            {
                let rect = |item: &Value| {
                    let coord = |k: &str| item["bbox"][k].as_f64().unwrap_or(0.);
                    let (x, y) = (coord("x"), coord("y"));
                    [x, y, x + coord("w"), y + coord("h")]
                };
                if b["type"] == "image" && include_images {
                    let path = assets
                        .path()
                        .join(format!("page-{index}.json-{}.png", images.len()));
                    image_bytes += fs::metadata(&path).map_err(|_| "Missing image")?.len();
                    if image_bytes > 96 * 1024 * 1024 {
                        return Err("图片过多，请拆分后转换".into());
                    }
                    images.push(serde_json::json!({"path":path,"rect":rect(b)}));
                }
                for l in b["lines"].as_array().into_iter().flatten() {
                    let rgb = v[3][lines.len()].as_u64().unwrap_or(0);
                    let color = [16u32, 8, 0].map(|shift| ((rgb >> shift) & 255) as f64 / 255.);
                    let f = &l["font"];
                    lines.push(serde_json::json!({"block":block,"color":color,"text":l["text"],"font":f["name"],"size":f["size"],"bold":f["weight"]=="bold","italic":f["style"]=="italic","rect":rect(l)}));
                }
            }
            let mut page =
                serde_json::json!({"bounds":[0,0,v[0],v[1]],"lines":lines,"images":images});
            if crate::export::scan::needed(&page) {
                cancelled(cancel)?;
                let scale = crate::export::scan::scale(&page, models)?;
                let key = (index, models, scale.to_bits());
                let cached = {
                    let mut state = self.state.lock();
                    if state.revision != rev {
                        return Err("文档已更新，请重新导出".into());
                    }
                    state.recognized.get(&key)
                };
                let tsv = if let Some(text) = cached.as_deref() {
                    text
                } else {
                    let reader = match &mut session {
                        Some(reader) => reader,
                        None => session.insert(ocr::Session::open(
                            &file,
                            &self.password,
                            models,
                            cancel,
                        )?),
                    };
                    reader.read(index, scale, cancel)?
                };
                bytes += tsv.len();
                if bytes > 8 * 1024 * 1024 {
                    return Err("请拆分后分批转换".into());
                }
                crate::export::scan::apply(&mut page, tsv, scale)?;
                cancelled(cancel)?;
                if cached.is_none() && tsv.len() <= 2 << 20 {
                    let text = Arc::<str>::from(tsv);
                    let mut state = self.state.lock();
                    if state.revision != rev {
                        return Err("文档已更新，请重新导出".into());
                    }
                    state.recognized.put(key, text, tsv.len());
                }
                if page["images"].as_array().is_some_and(Vec::is_empty) {
                    for j in 0..256 {
                        let file = assets.path().join(format!("page-{index}.json-{j}.png"));
                        let Ok(info) = fs::metadata(&file) else { break };
                        fs::remove_file(file).map_err(|_| "Temporary image cleanup failed")?;
                        image_bytes -= info.len();
                    }
                }
            }
            pages.push(page);
        }
        cancelled(cancel)?;
        drop(session);
        let out = temporary(self.folder.path(), suffix)?;
        let warnings = crate::export::export_checked(&serde_json::json!({"pages":pages}), kind, &out,report)?;
        cancelled(cancel)?;
        self.pin(rev, 0)?;
        Ok((out, warnings))
    }
    pub fn objects(
        &self,
        rev: u64,
        page: u32,
        cancel: &Cancel,
    ) -> Result<Arc<serde_json::Value>, String> {
        cancelled(cancel)?;
        let file = self.pin(rev, page)?;
        {
            let mut state = self.state.lock();
            if state.revision == rev {
                if let Some(items) = state.objects.get(&page) {
                    return Ok(items);
                }
            }
        }
        let out = temporary(self.folder.path(), ".json")?;
        run(
            &file,
            &self.password,
            Op::Objects,
            page,
            &out,
            "",
            [0.; 2],
            Some(cancel),
        )?;
        cancelled(cancel)?;
        let bytes = fs::read(out).map_err(|_| "无法读取页面对象")?;
        let items = Arc::new(serde_json::from_slice::<serde_json::Value>(&bytes)
            .map_err(|_| "无法解析页面对象")?);
        // Include the estimated cost of each JSON map and its hit rectangle.
        let count = items.as_array().ok_or("无法解析页面对象")?.len();
        let cost = bytes.len() + 1024 * count;
        cancelled(cancel)?;
        let mut state = self.state.lock();
        if state.revision != rev {
            return Err("Document changed".into());
        }
        state.objects.put(page, items.clone(), cost);
        Ok(items)
    }
    pub fn edit_object(
        &self,
        rev: u64,
        page: u32,
        q: &serde_json::Value,
        cancel: &Cancel,
    ) -> Result<u64, String> {
        let id = q["id"].as_u64().filter(|n| *n < 2048).ok_or("未选择对象")?;
        let delete = q["delete"] == true;
        let (op, input, pt) = match q["kind"].as_str() {
            Some("text") => {
                let value = if delete {
                    ""
                } else {
                    q["text"]
                        .as_str()
                        .filter(|s| !s.trim().is_empty() && !s.chars().any(char::is_control))
                        .ok_or("请填写单行文字")?
                };
                let pt = q["size"].as_f64().unwrap_or(0.);
                if pt != 0. && !(4.0..=144.0).contains(&pt) {
                    return Err("字号应为 4 至 144".into());
                }
                (Op::EditLine, value.to_owned(), pt as f32)
            }
            Some("image") => {
                let path = q["path"].as_str().unwrap_or("");
                if !path.is_empty() {
                    let meta = fs::symlink_metadata(path).map_err(|_| "无法读取图片")?;
                    if !meta.is_file()
                        || meta.len() > 24 * 1024 * 1024
                        || !matches!(
                            crate::office::format(Path::new(path)).as_str(),
                            "png" | "jpg" | "jpeg"
                        )
                    {
                        return Err("请选择 24 MB 以内的 PNG 或 JPEG".into());
                    }
                }
                let (x, y, scale) = (
                    q["dx"].as_f64().unwrap_or(0.),
                    q["dy"].as_f64().unwrap_or(0.),
                    q["scale"].as_f64().unwrap_or(1.),
                );
                if x.abs() > 10000. || y.abs() > 10000. || !(0.05..=5.).contains(&scale) {
                    return Err("图片参数超出范围".into());
                }
                (
                    Op::EditImage,
                    if delete {
                        String::new()
                    } else {
                        format!("{x},{y},{scale};{path}")
                    },
                    0.,
                )
            }
            _ => return Err("未知页面对象".into()),
        };
        let (out, pages) = self.transformed(rev, page, op, &input, [id as f32, pt], cancel)?;
        if matches!(op, Op::EditLine) && !delete {
            let text = temporary(self.folder.path(), ".txt")?;
            run(
                &out,
                &self.password,
                Op::Text,
                page,
                &text,
                "",
                [0.; 2],
                Some(cancel),
            )?;
            let actual = fs::read_to_string(text).map_err(|_| "文字复核失败")?;
            if !actual.contains(input.trim()) {
                return Err("替代字体无法准确写入文字，请更换内容".into());
            }
        }
        self.commit(rev, out, pages, cancel)
    }
    pub fn highlight(
        &self,
        rev: u64,
        page: u32,
        query: &str,
        cancel: &Cancel,
    ) -> Result<u64, String> {
        let query = query.trim();
        if query.is_empty() || query.len() > 1024 {
            return Err("请缩短查找内容".into());
        }
        let (out, pages) = self.transformed(rev, page, Op::Highlight, query, [0.; 2], cancel)?;
        self.commit(rev, out, pages, cancel)
    }
    // Only previously validated versions from the same local session are eligible.
    pub(crate) fn restore(
        &self,
        rev: u64,
        file: Arc<TempPath>,
        cancel: &Cancel,
    ) -> Result<(), String> {
        let mut s = self.state.lock();
        cancelled(cancel)?;
        if s.revision != rev {
            return Err("Document changed".into());
        }
        if let Some((root, key)) = &s.journal {
            crate::recovery::put(root, key, &file)?;
        }
        s.file = file;
        s.revision += 1;
        s.rendered.clear();
        s.objects.clear();
        s.recognized.clear();
        s.text.clear();
        Ok(())
    }
    pub fn note(
        &self,
        revision: u64,
        page: u32,
        text: &str,
        xy: [f32; 2],
        cancel: &Cancel,
    ) -> Result<u64, String> {
        if text.trim().is_empty() {
            return Err("Empty note".into());
        }
        let (out, pages) = self.transformed(revision, page, Op::Note, text, xy, cancel)?;
        self.commit(revision, out, pages, cancel)
    }
    fn commit(
        &self,
        revision: u64,
        out: TempPath,
        pages: u32,
        cancel: &Cancel,
    ) -> Result<u64, String> {
        let mut s = self.state.lock();
        cancelled(cancel)?;
        if s.revision != revision {
            return Err("COLLAB_CONFLICT: document changed".into());
        }
        if let Some((root, key)) = &s.journal {
            crate::recovery::put(root, key, &out)?;
        }
        s.file = Arc::new(out);
        s.revision += 1;
        s.rendered.clear();
        s.objects.clear();
        s.recognized.clear();
        s.text.clear();
        s.pages = pages;
        Ok(s.revision)
    }
    pub fn copy(&self, revision: u64) -> Result<Arc<TempPath>, String> {
        self.pin(revision, 0)
    }
}
#[cfg(feature = "lan")]
impl crate::lan::SharedDocument for Document {
    fn capture(&self, known: Option<u64>) -> Result<Option<crate::lan::SharedFile>, String> {
        if !self.password.as_bytes().is_empty() {
            return Err("Unlock before sharing".into());
        }
        let s = self.state.lock();
        if known == Some(s.revision) {
            return Ok(None);
        }
        Ok(Some(crate::lan::SharedFile {
            revision: s.revision,
            path: s.file.to_path_buf(),
            name: self.name.clone(),
            lease: Box::new(s.file.clone()),
        }))
    }
    fn apply(&self, edit: Value, base: u64, stop: &Cancel) -> Result<(), String> {
        let page = edit["page"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or("Missing page")?;
        if edit["kind"] == "widget" {
            return self
                .widget(
                    base,
                    page,
                    edit["widget"].as_u64().ok_or("Missing field")?,
                    edit["value"].as_str().ok_or("Missing value")?,
                    stop,
                )
                .map(|_| ());
        }
        if edit["kind"] != "note" {
            return Err("Unsupported edit".into());
        }
        let rect = &edit["rect"];
        let xy = [
            rect[0].as_f64().ok_or("Missing note x")? as f32,
            rect[1].as_f64().ok_or("Missing note y")? as f32,
        ];
        self.note(
            base,
            page,
            edit["text"].as_str().ok_or("Missing note")?,
            xy,
            stop,
        )
        .map(|_| ())
    }
}

pub(crate) fn page_count(path: &Path) -> Result<u32, String> {
    count(path, &CString::default())
}
pub(crate) fn repair(src: &Path, dest: &Path) -> Result<(), String> {
    run(
        src,
        &CString::default(),
        Op::Repair,
        0,
        dest,
        "",
        [0.; 2],
        None,
    )
    .map(|_| ())
}
