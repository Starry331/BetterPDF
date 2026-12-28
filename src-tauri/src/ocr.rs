//! Desktop OCR. One isolated Tesseract process per bounded group of pages.
//! Staging is private to this job and never shared between documents.
use super::{merge_page_ranges, str_opt};
use crate::{
    engine::{cancelled, Cancel, Engine},
    export::scan,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

const MAX_PAGES: usize = 10;
const MAX_IMAGES: u64 = 48 * 1024 * 1024;
const IO_ERROR: &str = "Cannot stage OCR data. Check available storage.";

struct Source<'a> {
    engine: &'a Engine,
    input: &'a Path,
    password: &'a str,
    cancel: &'a Cancel,
}

struct Batch {
    folder: TempDir,
    images: Vec<PathBuf>,
    // Order indexes unique images. This mapping never leaves the batch.
    order: Vec<usize>,
    digests: Vec<[u8; 32]>,
    bytes: u64,
    dpi: u32,
    limit: usize,
}

impl Batch {
    fn new(temp: &Path, dpi: u32) -> Result<Self, String> {
        let folder = tempfile::tempdir_in(temp).map_err(|_| IO_ERROR)?;
        // Tesseract's file-list reader copies paths into a fixed length buffer.
        // Long or non-portable paths use its direct single-image interface.
        let limit = match folder.path().to_str() {
            Some(s)
                if folder.path().is_absolute()
                    && s.len() < 230
                    && s.is_ascii()
                    && !s.chars().any(char::is_control) =>
            {
                MAX_PAGES
            }
            _ => 1,
        };
        Ok(Self {
            folder,
            images: vec![],
            order: vec![],
            digests: vec![],
            bytes: 0,
            dpi,
            limit,
        })
    }
    fn full(&self) -> bool {
        self.images.len() >= self.limit || self.order.len() >= 128 || self.bytes >= MAX_IMAGES
    }
    fn fingerprint(path: &Path, cancel: &Cancel) -> Result<[u8; 32], String> {
        let metadata = fs::symlink_metadata(path).map_err(|_| IO_ERROR)?;
        if !metadata.is_file() || metadata.len() == 0 || metadata.len() > 160 * 1024 * 1024 {
            return Err("Invalid OCR image".into());
        }
        let mut file = fs::File::open(path)
            .map_err(|_| IO_ERROR)?
            .take(metadata.len());
        let mut digest = Sha256::new();
        let mut buf = [0; 32768];
        while file.limit() > 0 {
            cancelled(cancel)?;
            let bytes = file.read(&mut buf).map_err(|_| IO_ERROR)?;
            if bytes == 0 {
                return Err("Incomplete OCR image".into());
            }
            digest.update(&buf[..bytes]);
        }
        Ok(digest.finalize().into())
    }
    // Render ahead only within this batch. Never retain a raster between jobs.
    fn prepare(
        &self,
        source: &Source,
        pages: impl Iterator<Item = usize>,
        scale: f64,
        gray: bool,
    ) -> Result<(), String> {
        let indices: Vec<_> = pages
            .take((self.limit - self.images.len()).min(6))
            .collect();
        if indices.len() < 2
            || self
                .folder
                .path()
                .join(format!("source-{}.png", indices[0]))
                .exists()
        {
            return Ok(());
        }
        cancelled(source.cancel)?;
        let result = source.engine.request(json!({"action":"ocr_render","input":source.input,
            "password":source.password,"assetDir":self.folder.path(),"indices":indices,"scale":scale,"gray":gray}),source.cancel)?;
        let done = result["done"]
            .as_u64()
            .filter(|&n| n > 0 && n <= indices.len() as u64)
            .ok_or(IO_ERROR)?;
        for index in indices.iter().take(done as usize) {
            let path = self.folder.path().join(format!("source-{index}.png"));
            let meta = fs::symlink_metadata(path).map_err(|_| IO_ERROR)?;
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if meta.file_attributes() & 0x400 != 0 {
                    return Err(IO_ERROR.into());
                }
            }
            if !meta.is_file() || meta.len() == 0 || meta.len() > 160 * 1024 * 1024 {
                return Err(IO_ERROR.into());
            }
        }
        Ok(())
    }
    fn render(
        &mut self,
        source: &Source,
        index: usize,
        scale: f64,
        rotate: bool,
    ) -> Result<bool, String> {
        let root = self.folder.path();
        let image = root.join(format!("{}.png", self.images.len()));
        let staged = root.join(format!("source-{index}.png"));
        if staged.exists() {
            fs::rename(staged, &image).map_err(|_| IO_ERROR)?;
        } else {
            source.engine.request(json!({"action":"render","input":source.input,"password":source.password,"page":index,"scale":scale,"output":image}),source.cancel)?;
        }
        // Hash the rendered input, including dimensions, before orientation.
        // Repeated scans share recognition only within the same DPI and job.
        if self.limit > 1 {
            let digest = Self::fingerprint(&image, source.cancel)?;
            if let Some(existing) = self.digests.iter().position(|d| *d == digest) {
                self.order.push(existing);
                fs::remove_file(image).map_err(|_| IO_ERROR)?;
                return Ok(false);
            }
            self.digests.push(digest);
        }
        self.order.push(self.images.len());
        let mut uncertain = false;
        let image = if rotate {
            match source.orientation(&image, self.dpi)? {
                None => {
                    uncertain = true;
                    image
                }
                Some(0) => image,
                Some(angle) => {
                    let scratch = tempfile::tempdir_in(root).map_err(|_| IO_ERROR)?;
                    let single = scratch.path().join("source.pdf");
                    let rotated = scratch.path().join("rotated.pdf");
                    let dest = root.join(format!("{}-fixed.png", self.images.len()));
                    source.engine.request(json!({"action":"extract","input":source.input,"password":source.password,"output":single,"options":{"pages":(index+1).to_string()}}),source.cancel)?;
                    source.engine.request(json!({"action":"rotate","input":single,"output":rotated,"options":{"angle":angle}}),source.cancel)?;
                    source.engine.request(json!({"action":"render","input":rotated,"page":0,"scale":scale,"output":dest}),source.cancel)?;
                    fs::remove_file(image).map_err(|_| IO_ERROR)?;
                    dest
                }
            }
        } else {
            image
        };
        let meta = fs::symlink_metadata(&image).map_err(|_| IO_ERROR)?;
        if !meta.is_file() || meta.len() == 0 || meta.len() > 160 * 1024 * 1024 {
            return Err("Invalid OCR image".into());
        }
        self.bytes += meta.len();
        self.images.push(image);
        Ok(uncertain)
    }
    fn recognize(&self, source: &Source, models: &str, pdf: bool) -> Result<PathBuf, String> {
        cancelled(source.cancel)?;
        let root = self.folder.path();
        let list = root.join("images.txt");
        let input = if self.images.len() == 1 {
            &self.images[0]
        } else {
            let mut lines = String::new();
            for image in &self.images {
                lines.push_str(image.to_str().ok_or(IO_ERROR)?);
                lines.push('\n');
            }
            fs::write(&list, lines).map_err(|_| IO_ERROR)?;
            &list
        };
        let out = root.join("result");
        fs::create_dir(&out).map_err(|_| IO_ERROR)?;
        let base = out.join("text");
        let mut reads: Vec<&Path> = self.images.iter().map(PathBuf::as_path).collect();
        if self.images.len() > 1 {
            reads.push(&list);
        }
        let mut cmd = source.engine.command("tesseract", &reads, &[&out])?;
        cmd.arg(input).arg(&base).args([
            "-l",
            models,
            "--dpi",
            &self.dpi.to_string(),
            "--psm",
            "3",
        ]);
        if pdf {
            cmd.arg("pdf");
        } else {
            cmd.args(["-c", "tessedit_create_tsv=1"]);
        }
        // Diagnostics from Tesseract may include private file paths.
        source
            .engine
            .execute(
                cmd,
                source.cancel,
                (300 * self.images.len() as u64).min(900),
            )
            .map_err(|e| match e.as_str() {
                "CANCELLED" | "Operation timed out" => e,
                _ => "OCR failed. Check the document and available storage.".to_owned(),
            })?;
        cancelled(source.cancel)?;
        let path = base.with_extension(if pdf { "pdf" } else { "tsv" });
        let file = fs::symlink_metadata(&path).map_err(|_| "Missing OCR output")?;
        if !file.is_file() || file.len() == 0 {
            return Err("Invalid OCR output".into());
        }
        Ok(path)
    }
}

impl Source<'_> {
    fn orientation(&self, image: &Path, dpi: u32) -> Result<Option<u16>, String> {
        let mut cmd = self.engine.command("tesseract", &[image], &[])?;
        cmd.arg(image).args([
            "stdout",
            "-l",
            "osd",
            "--dpi",
            &dpi.to_string(),
            "--psm",
            "0",
        ]);
        let text = match self.engine.execute(cmd, self.cancel, 90) {
            Ok(output) => output,
            Err(e) => {
                cancelled(self.cancel)?;
                if e == "Operation timed out" {
                    return Err(e);
                }
                return Ok(None);
            }
        };
        let value = |key: &str| {
            text.lines()
                .find_map(|line| line.strip_prefix(key))
                .map(str::trim)
        };
        let confidence = value("Orientation confidence:").and_then(|v| v.parse::<f64>().ok());
        if !confidence.is_some_and(|n| n.is_finite() && n >= 5.) {
            return Ok(None);
        }
        Ok(value("Rotate:")
            .and_then(|v| v.parse().ok())
            .filter(|v| matches!(v, 0 | 90 | 180 | 270)))
    }
}

pub(super) fn editable(
    engine: &Engine,
    input: &Path,
    password: &str,
    temp: &Path,
    models: &str,
    pages: &mut [Value],
    cancel: &Cancel,
    progress: &dyn Fn(f64, &str),
) -> Result<(), String> {
    let source = Source {
        engine,
        input,
        password,
        cancel,
    };
    let mut scans = vec![];
    for (i, page) in pages.iter().enumerate() {
        cancelled(cancel)?;
        if scan::needed(page) {
            let scale = scan::scale(page, models)?;
            scans.push((i, scale, (72. * scale).round() as u32));
        }
    }
    let mut left = 64 * 1024 * 1024usize;
    let mut cursor = 0;
    while cursor < scans.len() {
        let start = cursor;
        let dpi = scans[start].2;
        let mut batch = Batch::new(temp, dpi)?;
        while cursor < scans.len() && !batch.full() && scans[cursor].2 == dpi {
            let (index, scale, _) = scans[cursor];
            progress(
                0.1 + 0.7 * cursor as f64 / scans.len() as f64,
                "Recognizing text",
            );
            batch.prepare(
                &source,
                scans[cursor..]
                    .iter()
                    .take_while(|p| p.1 == scale)
                    .map(|p| p.0),
                scale,
                true,
            )?;
            batch.render(&source, index, scale, false)?;
            cursor += 1;
        }
        let output = batch.recognize(&source, models, false)?;
        let limit = left.min((cursor - start) * scan::MAX_TSV);
        let mut tsv = String::new();
        fs::File::open(output)
            .map_err(|_| IO_ERROR)?
            .take(limit as u64 + 1)
            .read_to_string(&mut tsv)
            .map_err(|_| "Invalid OCR text")?;
        if tsv.len() > limit {
            return Err("OCR output too large. Split the document first.".into());
        }
        let sections = scan::sections(&tsv, batch.images.len())?;
        for (&(index, scale, _), &slot) in scans[start..cursor].iter().zip(&batch.order) {
            cancelled(cancel)?;
            let section = sections[slot];
            // Charge repeated output too, otherwise a large repeated scan
            // could bypass the decoded layout budget.
            left = left
                .checked_sub(section.len())
                .ok_or("OCR output too large. Split the document first.")?;
            scan::apply(&mut pages[index], section, scale)?;
        }
    }
    Ok(())
}

pub(super) fn searchable(
    engine: &Engine,
    input: &Path,
    password: &str,
    output: &Path,
    temp: &Path,
    options: &Value,
    cancel: &Cancel,
    progress: &dyn Fn(f64, &str),
) -> Result<bool, String> {
    let source = Source {
        engine,
        input,
        password,
        cancel,
    };
    let count = |path: &Path, pw: &str| -> Result<usize, String> {
        engine.request(
            json!({"action":"page_count","input":path,"password":pw}),
            cancel,
        )?["pages"]
            .as_u64()
            .filter(|n| (1..=20000).contains(n))
            .map(|n| n as usize)
            .ok_or_else(|| "Invalid OCR page count".into())
    };
    let workspace = tempfile::tempdir_in(temp).map_err(|_| IO_ERROR)?;
    let temp = workspace.path();
    // Only exchange page numbers with the parser, never document text.
    let plan = engine.request(
        json!({"action":"ocr_plan","input":input,"password":password,"assetDir":temp}),
        cancel,
    )?;
    let total = plan["pages"]
        .as_u64()
        .filter(|n| (1..=20000).contains(n))
        .ok_or("Invalid OCR page count")? as usize;
    let keep = plan["keep"].as_array().ok_or("Missing OCR page plan")?;
    let mut native = vec![None; total];
    for (slot, index) in keep.iter().enumerate() {
        let i = index
            .as_u64()
            .filter(|v| *v < total as u64)
            .ok_or("Invalid OCR page plan")? as usize;
        if native[i].replace(slot + 1).is_some() {
            return Err("Duplicate OCR page".into());
        }
    }
    let preserved = temp.join("native.pdf");
    if !keep.is_empty()
        && (!fs::symlink_metadata(&preserved).is_ok_and(|m| m.is_file())
            || count(&preserved, "")? != keep.len())
    {
        return Err("Incomplete native text pages".into());
    }
    cancelled(cancel)?;
    let models = str_opt(options, "language", "chi_sim+chi_tra+eng");
    if !matches!(
        models,
        "chi_sim+chi_tra+eng" | "chi_sim+eng" | "chi_tra+eng" | "eng"
    ) {
        return Err("Unsupported OCR language".into());
    }
    let dpi = options["dpi"].as_f64().unwrap_or(200.);
    if !(72.0..=288.0).contains(&dpi) {
        return Err("OCR resolution must be 72–288 DPI".into());
    }
    let rotate = options["autoRotate"].as_bool().unwrap_or(true);
    let mut parts = vec![];
    let mut uncertain = false;
    let mut cursor = 0;
    while cursor < total {
        // A mixed batch can have native text between two scans. Keep a
        // source slot per original page and merge adjacent runs at the end.
        let mut batch = Batch::new(temp, dpi.round() as u32)?;
        let start = cursor;
        while cursor < total && !batch.full() {
            cancelled(cancel)?;
            if native[cursor].is_none() {
                batch.prepare(
                    &source,
                    (cursor..total).filter(|&i| native[i].is_none()),
                    dpi / 72.,
                    false,
                )?;
                uncertain |= batch.render(&source, cursor, dpi / 72., rotate)?;
            }
            cursor += 1;
        }
        let part = temp.join(format!("ocr-{start}.pdf"));
        if !batch.images.is_empty() {
            let pdf = batch.recognize(&source, models, true)?;
            fs::rename(pdf, &part).map_err(|_| IO_ERROR)?;
        }
        let mut slots = batch.order.iter();
        let mut sequence = &native[start..cursor];
        while let Some(first) = sequence.first() {
            let is_text = first.is_some();
            let len = sequence
                .iter()
                .take_while(|v| v.is_some() == is_text)
                .count();
            let (run, rest) = sequence.split_at(len);
            let file = if is_text { &preserved } else { &part };
            let mut indices = Vec::with_capacity(len);
            for index in run {
                let slot = match index {
                    Some(n) => *n,
                    None => *slots.next().ok_or("Missing recognized page")? + 1,
                };
                indices.push(slot.to_string());
            }
            parts.push(json!({"file":file,"range":indices.join(",")}));
            sequence = rest;
        }
        progress(0.9 * cursor as f64 / total as f64, "Recognizing text");
    }
    if keep.len() == total {
        // The parser already checked page count. Avoid rewriting a native-only file.
        fs::rename(&preserved, output).map_err(|_| IO_ERROR)?;
    } else {
        merge_page_ranges(engine, parts, output, temp, cancel)?;
    }
    if keep.len() != total && count(output, "")? != total {
        return Err("Incomplete OCR document. Original retained.".into());
    }
    Ok(uncertain)
}
