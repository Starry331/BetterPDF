//! One LibreOfficeKit instance per isolated conversion process. Avoid desktop
//! single-instance IPC. ABI prefixes from include/LibreOfficeKit/LibreOfficeKit.h.
//! https://github.com/LibreOffice/core/blob/master/include/LibreOfficeKit/LibreOfficeKitInit.h
use std::{
    ffi::{c_char, c_void, CString},
    mem::{size_of, transmute},
    os::windows::ffi::OsStrExt,
    path::Path,
    ptr::null,
};

#[repr(C)]
struct Object<T> {
    class: *const T,
}
type Office = *mut Object<OfficeClass>;
type Document = *mut Object<DocumentClass>;
type Init = unsafe extern "C" fn(*const c_char, *const c_char) -> Office;
#[repr(C)]
struct OfficeClass {
    size: usize,
    destroy: unsafe extern "C" fn(Office),
    load: unsafe extern "C" fn(Office, *const c_char) -> Document,
}
#[repr(C)]
struct DocumentClass {
    size: usize,
    destroy: unsafe extern "C" fn(Document),
    save: unsafe extern "C" fn(Document, *const c_char, *const c_char, *const c_char) -> i32,
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetDefaultDllDirectories(flags: u32) -> i32;
    fn AddDllDirectory(path: *const u16) -> *mut c_void;
    fn LoadLibraryExW(path: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
    fn GetProcAddress(handle: *mut c_void, name: *const c_char) -> *mut c_void;
}
fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}
fn url(path: &Path) -> Result<CString, String> {
    let url = tauri::Url::from_file_path(path).map_err(|_| "Invalid Office path")?;
    CString::new(url.as_str()).map_err(|_| "Invalid Office URL".into())
}
unsafe fn checked_class<T>(obj: *mut Object<T>) -> Result<*const T, String> {
    if obj.is_null() {
        return Err("Office object unavailable".into());
    }
    let class = (*obj).class;
    if class.is_null() || *class.cast::<usize>() < size_of::<T>() {
        return Err("Incompatible Office runtime".into());
    }
    Ok(class)
}
pub fn convert(
    resources: &Path,
    profile: &Path,
    input: &Path,
    output: &Path,
    format: &str,
) -> Result<(), String> {
    if !matches!(format, "pdf" | "docx" | "pptx" | "xlsx") {
        return Err("Unsupported Office format".into());
    }
    let program = resources.join("runtime/office/program");
    let install = CString::new(
        program
            .to_str()
            .ok_or("Invalid Office runtime")?
            .trim_start_matches(r"\\?\"),
    )
    .map_err(|_| "Invalid Office directory")?;
    let profile = url(profile)?;
    let input = url(input)?;
    let output = url(output)?;
    let format = CString::new(format).map_err(|_| "Invalid format")?;
    // Limit library resolution to the bundled program directory and System32.
    // Both the directory registration and module live only until this worker exits.
    unsafe {
        const SEARCH: u32 = 0x400 | 0x800;
        if SetDefaultDllDirectories(SEARCH) == 0
            || AddDllDirectory(wide(&program).as_ptr()).is_null()
        {
            return Err("Cannot configure Office library search".into());
        }
        let mut hook = std::ptr::null_mut();
        for name in ["sofficeapp.dll", "mergedlo.dll"] {
            let lib = LoadLibraryExW(
                wide(&program.join(name)).as_ptr(),
                std::ptr::null_mut(),
                SEARCH | 0x100,
            );
            if !lib.is_null() {
                hook = GetProcAddress(lib, c"libreofficekit_hook_2".as_ptr());
                if !hook.is_null() {
                    break;
                }
            }
        }
        if hook.is_null() {
            return Err("Bundled LibreOfficeKit entry point not found".into());
        }
        let init: Init = transmute(hook);
        let office = init(install.as_ptr(), profile.as_ptr());
        let api = checked_class(office).map_err(|_| "Bundled Office initialization failed")?;
        let document = ((*api).load)(office, input.as_ptr());
        let result = match checked_class(document) {
            Ok(doc) => {
                let saved = ((*doc).save)(document, output.as_ptr(), format.as_ptr(), null());
                ((*doc).destroy)(document);
                if saved == 0 {
                    Err("Office export failed".into())
                } else {
                    Ok(())
                }
            }
            Err(_) => Err("Office could not open the document".into()),
        };
        ((*api).destroy)(office);
        result
    }
}
