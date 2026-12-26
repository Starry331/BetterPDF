//! A single owner keeps MuPDF's allocator and OCR model alive for one export.
use super::{cancelled, path, Cancel, Mutex, Path};
use std::{
    ffi::{c_char, c_void, CStr, CString},
    ptr::NonNull,
    sync::{atomic::AtomicBool, Arc},
    time::Duration,
};

unsafe extern "C" {
    fn bpdf_ocr_open(
        path: *const c_char,
        password: *const c_char,
        models: *const c_char,
    ) -> *mut c_void;
    fn bpdf_ocr_read(
        session: *mut c_void,
        index: i32,
        scale: f32,
        stop: *const AtomicBool,
    ) -> *const c_char;
    fn bpdf_ocr_drop(session: *mut c_void);
}

pub(super) fn acquire(
    stop: Option<&Cancel>,
) -> Result<parking_lot::MutexGuard<'static, ()>, String> {
    static OCR: Mutex<()> = Mutex::new(());
    loop {
        if let Some(stop) = stop {
            cancelled(stop)?;
        }
        if let Some(guard) = OCR.try_lock_for(Duration::from_millis(40)) {
            return Ok(guard);
        }
    }
}

pub(super) struct Session {
    handle: NonNull<c_void>,
    _guard: parking_lot::MutexGuard<'static, ()>,
}

impl Session {
    pub(super) fn open(
        file: &Path,
        password: &CStr,
        models: &str,
        stop: &Cancel,
    ) -> Result<Self, String> {
        let input = path(file)?;
        let models = CString::new(models).map_err(|_| "无效的识别语言")?;
        let guard = acquire(Some(stop))?;
        cancelled(stop)?;
        // SAFETY: all arguments are null-terminated, and C consumes them during open.
        let ptr = unsafe { bpdf_ocr_open(input.as_ptr(), password.as_ptr(), models.as_ptr()) };
        let handle = NonNull::new(ptr).ok_or("无法载入文档或本地识别模型")?;
        Ok(Self {
            handle,
            _guard: guard,
        })
    }
    pub(super) fn read(&mut self, page: u32, scale: f64, stop: &Cancel) -> Result<&str, String> {
        cancelled(stop)?;
        let page = i32::try_from(page).map_err(|_| "无效的识别页码")?;
        // SAFETY: self owns the handle, and the flag outlives the synchronous call.
        let text =
            unsafe { bpdf_ocr_read(self.handle.as_ptr(), page, scale as f32, Arc::as_ptr(stop)) };
        cancelled(stop)?;
        if text.is_null() {
            return Err(format!(
                "第 {} 页识别失败，请检查图片或拆分文档后重试",
                page + 1
            ));
        }
        // SAFETY: native storage remains live until the next mutable borrow or drop.
        let tsv = unsafe { CStr::from_ptr(text) }
            .to_str()
            .map_err(|_| "识别文字编码无效")?;
        Ok(crate::export::scan::sections(tsv, 1)?[0])
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: only this owner can drop the handle. The guard is still held.
        unsafe { bpdf_ocr_drop(self.handle.as_ptr()) };
    }
}
