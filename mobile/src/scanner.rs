// SPDX-License-Identifier: AGPL-3.0-only
use bpdf_core::{cancelled, Cancel};
use serde_json::{json, Value};
use std::{
    ffi::{c_char, CString},
    fs,
    path::Path,
    sync::{atomic::AtomicBool, Arc},
};

unsafe extern "C" {
    fn bpdf_scan(
        input: *const c_char,
        dest: *const c_char,
        corners: *mut f32,
        crop: i32,
        mode: i32,
        preview: i32,
        turns: i32,
        stop: *const AtomicBool,
    ) -> i32;
}

// The mobile shells normalize orientation and convert camera/library input to RGB JPEG.
// Keep only the currently selected page in memory, even for a long scan.
pub fn page(q: &Value, cancel: &Cancel) -> Result<Value, String> {
    let path = |key: &str| q[key].as_str().map(Path::new).ok_or("缺少扫描路径");
    let src = path("source")?;
    let dest = path("dest")?;
    let meta = fs::symlink_metadata(src).map_err(|_| "找不到照片")?;
    if !meta.is_file()
        || meta.len() > 32 << 20
        || src.parent() != dest.parent()
        || !matches!(
            dest.file_name().and_then(|s| s.to_str()),
            Some("preview.jpg" | "final.jpg")
        )
        || src.file_name().and_then(|s| s.to_str()) != Some("source.jpg")
        || dest.is_symlink()
    {
        return Err("请使用扫描工作区中的照片".into());
    }
    let mode = q["filter"]
        .as_u64()
        .filter(|x| *x < 5)
        .ok_or("不支持此滤镜")?;
    let mut corners = [0f32; 8];
    let crop = if q["corners"].is_array() {
        corners = serde_json::from_value(q["corners"].clone()).map_err(|_| "请重新选择四角")?;
        2
    } else if q["auto"] == true {
        1
    } else {
        0
    };
    let input = CString::new(src.as_os_str().as_encoded_bytes()).map_err(|_| "无效照片")?;
    let output = CString::new(dest.as_os_str().as_encoded_bytes()).map_err(|_| "无效输出")?;
    cancelled(cancel)?;
    let found = unsafe {
        bpdf_scan(
            input.as_ptr(),
            output.as_ptr(),
            corners.as_mut_ptr(),
            crop,
            mode as i32,
            (dest.file_name().unwrap() == "preview.jpg") as i32,
            (q["turns"].as_u64().unwrap_or(0) % 4) as i32,
            Arc::as_ptr(cancel),
        )
    };
    cancelled(cancel)?;
    if found < 0 {
        return Err("无法处理照片，请检查四角范围或更换图片".into());
    }
    Ok(json!({"cropped":found==1,"corners":corners}))
}
