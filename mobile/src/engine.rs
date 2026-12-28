//! Native adapter for the same bounded CAJ/HN parser used by the desktop workers.
use crate::pdf::Document;
#[cfg(test)]
pub use bpdf_core::fresh_cancel;
pub use bpdf_core::{cancelled, Cancel};
use serde_json::{json, Value};
use std::{
    ffi::{c_char, CString},
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    sync::Arc,
};

// The C caller holds a contiguous grayscale pixmap and 32 writable bytes.
// Use the existing platform-accelerated digest instead of hashing row by row.
#[no_mangle]
unsafe extern "C" fn bpdf_scan_digest(samples: *const u8, len: usize, output: *mut u8) -> i32 {
    if samples.is_null() || output.is_null() || len == 0 || len > 8_020_000 { return 0; }
    let image = std::slice::from_raw_parts(samples, len);
    let hash = ring::digest::digest(&ring::digest::SHA256, image);
    std::ptr::copy_nonoverlapping(hash.as_ref().as_ptr(), output, 32);
    1
}

#[no_mangle]
unsafe extern "C" fn bpdf_interrupted(stop: *const AtomicBool) -> i32 {
    (*stop).load(Ordering::Acquire) as i32
}
unsafe extern "C" {
    fn bpdf_convert(
        files: *const *const c_char,
        flip: *const u8,
        n: i32,
        out: *const c_char,
        reflow: i32,
        stop: *const AtomicBool,
    ) -> i32;
}
pub(crate) fn convert(
    files: &[PathBuf],
    flip: &[u8],
    dest: &Path,
    reflow: bool,
    stop: &Cancel,
) -> Result<(), String> {
    cancelled(stop)?;
    if files.len() != flip.len() || files.is_empty() || files.len() > 20000 {
        return Err("Invalid input list".into());
    }
    let path = |p: &Path| CString::new(p.to_str().ok_or("File name")?).map_err(|_| "Path");
    let paths = files
        .iter()
        .map(|p| path(p))
        .collect::<Result<Vec<_>, _>>()?;
    let names = paths.iter().map(|v| v.as_ptr()).collect::<Vec<_>>();
    let pages = unsafe {
        bpdf_convert(
            names.as_ptr(),
            flip.as_ptr(),
            files.len() as i32,
            path(dest)?.as_ptr(),
            reflow as i32,
            Arc::as_ptr(stop),
        )
    };
    cancelled(stop)?;
    if pages < 1 {
        return Err("Cannot convert supplied document".into());
    }
    if super::pdf::page_count(dest)? != pages as u32 {
        return Err("Page count mismatch".into());
    }
    Ok(())
}
pub struct Engine;
impl Engine {
    pub fn request(&self, q: Value, stop: &Cancel) -> Result<Value, String> {
        cancelled(stop)?;
        let field = |key: &str| {
            q[key]
                .as_str()
                .map(Path::new)
                .ok_or("Invalid CAJ work file")
        };
        match q["action"].as_str() {
            Some("info") => return Ok(json!({"pages":crate::pdf::page_count(field("input")?)?})),
            Some("images_pdf") => {
                let files: Vec<PathBuf> =
                    serde_json::from_value(q["inputs"].clone()).map_err(|_| "Invalid pages")?;
                let flips: Vec<bool> = serde_json::from_value(q["flipVertical"].clone())
                    .map_err(|_| "Invalid orientation")?;
                convert(
                    &files,
                    &flips.into_iter().map(u8::from).collect::<Vec<_>>(),
                    field("output")?,
                    false,
                    stop,
                )?;
            }
            Some("repair") => crate::pdf::repair(field("input")?, field("output")?)?,
            _ => return Err("Unknown CAJ action".into()),
        }
        Ok(Value::Null)
    }
}
pub fn import(src: &Path, dir: &Path, stop: &Cancel) -> Result<Document, String> {
    cancelled(stop)?;
    let m = fs::symlink_metadata(src).map_err(|_| "File unavailable")?;
    if !m.is_file() || m.len() > 128 * 1024 * 1024 {
        return Err("Select a regular file up to 128 MiB".into());
    }
    let tmp = tempfile::tempdir_in(dir).map_err(|_| "Cannot create workspace")?;
    let ext = crate::office::format(src);
    let input = tmp.path().join("source").with_extension(&ext);
    let dest = tmp.path().join("converted.pdf");
    fs::copy(src, &input).map_err(|_| "File copy failed")?;
    match ext.as_str() {
        "caj" | "nh" | "hn" => crate::caj::convert(&Engine, &input, &dest, tmp.path(), stop)
            .map_err(|_| "Unsupported or damaged CAJ/HN document")?,
        "docx" | "pptx" | "xlsx" => {
            let package = zip::ZipArchive::new(fs::File::open(&input).map_err(|_| "无法读取文档")?)
                .map_err(|_| "无效的 Office 文档")?;
            if package.len() > 4096
                || package.decompressed_size().unwrap_or(u128::MAX) > 128 * 1024 * 1024
            {
                return Err("文档展开后超过移动端上限".into());
            }
            if ext == "pptx" {
                let slides = crate::sheets::slides(&input, tmp.path(), stop)?;
                convert(&slides, &vec![0; slides.len()], &dest, true, stop)?;
                if crate::pdf::page_count(&dest)? < slides.len() as u32 {
                    return Err("部分幻灯片未能转换，请使用桌面版".into());
                }
            } else if ext == "xlsx" {
                let html = tmp.path().join("sheets.html");
                crate::sheets::render(&input, &html, stop)?;
                convert(&[html], &[0], &dest, true, stop)?;
            } else {
                let book =
                    crate::office::page(&input, 0, "", "").map_err(|_| "无法读取文档内容")?;
                if book.total == 0 {
                    return Err("未找到可重排的文字，请使用桌面版转换图形文档".into());
                }
                convert(&[input], &[0], &dest, true, stop)?;
            }
        }
        "epub" | "txt" => {
            if ext == "epub" {
                let archive =
                    zip::ZipArchive::new(fs::File::open(&input).map_err(|_| "EPUB unavailable")?)
                        .map_err(|_| "Invalid EPUB")?;
                if archive.len() > 4096
                    || archive.decompressed_size().unwrap_or(u128::MAX) > 128 * 1024 * 1024
                {
                    return Err("EPUB exceeds size limits".into());
                }
            }
            convert(&[input], &[0], &dest, true, stop)?;
        }
        "png" | "jpg" | "jpeg" | "bmp" => convert(&[input], &[0], &dest, false, stop)?,
        _ => return Err("Unsupported file format".into()),
    }
    cancelled(stop)?;
    Document::import(&dest, "", dir)
}

#[test]
fn office_import_rejects_invalid_and_cancelled_files_without_leaving_work() {
    let dir = tempfile::tempdir().unwrap();
    let stop = fresh_cancel();
    stop.store(true, Ordering::Release);
    for ext in ["docx", "pptx", "xlsx"] {
        let original = dir.path().join(format!("不完整.{ext}"));
        fs::write(&original, b"PK\x03\x04").unwrap();
        assert!(matches!(import(&original,dir.path(),&stop),Err(msg) if msg=="CANCELLED"));
        assert!(import(&original, dir.path(), &fresh_cancel()).is_err());
        assert_eq!(fs::read(&original).unwrap(), b"PK\x03\x04");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        fs::remove_file(original).unwrap();
    }
}
