//! One LibreOfficeKit instance per isolated conversion process. Avoid desktop
//! single-instance IPC. ABI prefixes from include/LibreOfficeKit/LibreOfficeKit.h.
//! https://github.com/LibreOffice/core/blob/master/include/LibreOfficeKit/LibreOfficeKitInit.h
use std::{
    ffi::{c_char, c_void, CStr, CString},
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
    error: unsafe extern "C" fn(Office) -> *mut c_char,
    load_options: unsafe extern "C" fn(Office, *const c_char, *const c_char) -> Document,
    free_error: unsafe extern "C" fn(*mut c_char),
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
// Never propagate an engine message: it can include an original path or content.
unsafe fn reason(office: Office, api: *const OfficeClass) -> &'static str {
    let p = ((*api).error)(office);
    if p.is_null() {
        return "no diagnostic";
    }
    let detail = CStr::from_ptr(p).to_string_lossy().to_lowercase();
    ((*api).free_error)(p);
    for (term, label) in [
        ("access", "access denied"),
        ("permission", "permission denied"),
        ("password", "password required"),
        ("not found", "missing resource"),
        ("does not exist", "missing file"),
        ("temporary", "temporary storage"),
        ("empty reference", "empty reference"),
        ("filter", "filter unavailable"),
        ("exception", "conversion exception"),
        ("url", "invalid URL"),
        ("service", "service unavailable"),
    ] {
        if detail.contains(term) {
            return label;
        }
    }
    "unclassified"
}
pub fn convert(resources: &Path, input: &Path, output: &Path, format: &str) -> Result<(), String> {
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
    // Office also opens sibling files for locking. Keep those writes wholly
    // within a fresh private directory. Never grant access to the source folder.
    let extension = input
        .extension()
        .and_then(|v| v.to_str())
        .ok_or("Missing Office extension")?
        .to_ascii_lowercase();
    if !matches!(
        extension.as_str(),
        "doc" | "docx" | "ppt" | "pptx" | "xls" | "xlsx"
    ) {
        return Err("Unsupported Office source".into());
    }
    let stage = tempfile::tempdir().map_err(|_| "Office scratch directory unavailable")?;
    let slides = matches!(extension.as_str(), "pptx" | "ppt");
    let source = stage.path().join("input").with_extension(extension);
    let target = stage.path().join("result").with_extension(format);
    let mut reader = std::fs::File::open(input).map_err(|_| "Cannot read selected Office file")?;
    let mut writer = std::fs::File::create(&source).map_err(|_| "Cannot stage Office file")?;
    std::io::copy(&mut reader, &mut writer).map_err(|_| "Cannot stage Office data")?;
    drop(writer);
    let profile_dir = crate::jobs::office_profile(stage.path())?;
    if slides {
        return convert_slides(&program, &profile_dir, &source, output, format);
    }
    let profile = url(&profile_dir)?;
    let input = url(&source)?;
    let destination = url(&target)?;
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
        use std::io::Write;
        println!("BPDF_OFFICE:initialize");
        std::io::stdout()
            .flush()
            .map_err(|_| "Office status unavailable")?;
        let office = init(install.as_ptr(), profile.as_ptr());
        let api = checked_class(office).map_err(|_| "Bundled Office initialization failed")?;
        println!("BPDF_OFFICE:load");
        std::io::stdout()
            .flush()
            .map_err(|_| "Office status unavailable")?;
        let document = ((*api).load_options)(
            office,
            input.as_ptr(),
            c"Batch=true,EnableMacrosExecution=false,MacroSecurityLevel=3".as_ptr(),
        );
        let result = match checked_class(document) {
            Ok(doc) => {
                println!("BPDF_OFFICE:export");
                let saved = ((*doc).save)(document, destination.as_ptr(), format.as_ptr(), null());
                println!("BPDF_OFFICE:close document");
                ((*doc).destroy)(document);
                if saved == 0 {
                    Err(format!("Office export failed ({})", reason(office, api)))
                } else {
                    Ok(())
                }
            }
            Err(_) => Err(format!(
                "Office could not open the document ({})",
                reason(office, api)
            )),
        };
        println!("BPDF_OFFICE:shutdown");
        ((*api).destroy)(office);
        result?;
        std::fs::copy(&target, output).map_err(|_| "Could not collect Office output")?;
        Ok(())
    }
}

// Impress creates interactive views on LibreOfficeKit load. Invoke the
// bundled batch entry point directly, in the same AppContainer and parent
// Job Object. The worker always owns a new profile and a private input copy.
fn convert_slides(
    program: &Path,
    profile: &Path,
    input: &Path,
    output: &Path,
    format: &str,
) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    let filter = match format {
        "pdf" => "pdf:impress_pdf_Export",
        "pptx" => "pptx:Impress MS PowerPoint 2007 XML",
        _ => return Err("Unsupported presentation format".into()),
    };
    let stage = input.parent().ok_or("Missing presentation workspace")?;
    let out_dir = stage.join("slides");
    std::fs::create_dir(&out_dir).map_err(|_| "Cannot stage presentation")?;
    let profile_url =
        tauri::Url::from_directory_path(profile).map_err(|_| "Invalid Office profile")?;
    let result = out_dir.join("input").with_extension(format);
    let mut cmd = Command::new(program.join("soffice.bin"));
    cmd.current_dir(program)
        .creation_flags(0x08000000)
        .env("PATH", program)
        .env("SAL_DISABLE_OPENGL", "1")
        .env("SAL_DISABLE_PRINTERLIST", "1")
        .arg(format!("-env:UserInstallation={profile_url}"))
        .args([
            "--headless",
            "--invisible",
            "--nologo",
            "--nodefault",
            "--nofirststartwizard",
            "--nolockcheck",
            "--norestore",
            "--convert-to",
            filter,
            "--outdir",
        ])
        .arg(&out_dir)
        .arg(input)
        .stdin(Stdio::from(
            std::fs::File::options()
                .read(true)
                .write(true)
                .create_new(true)
                .open(stage.join("batch.in"))
                .map_err(|_| "Cannot prepare batch input")?,
        ));
    // Suppress Office diagnostics, which may contain arbitrary document data.
    for attempt in 0..2 {
        println!("BPDF_OFFICE:load");
        let sink =
            std::fs::File::create(stage.join("batch.log")).map_err(|_| "Cannot stage status")?;
        cmd.stdout(sink.try_clone().map_err(|_| "Cannot stage status")?)
            .stderr(sink);
        let status = cmd.status().map_err(|_| "Cannot start isolated Impress")?;
        if status.code() == Some(81) && attempt == 0 && !result.exists() {
            continue;
        }
        if !status.success() {
            return Err(format!("Impress exited ({})", status.code().unwrap_or(-1)));
        }
        break;
    }
    let meta =
        std::fs::symlink_metadata(&result).map_err(|_| "Impress did not produce an output file")?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > 2 * 1024 * 1024 * 1024 {
        return Err("Invalid presentation output".into());
    }
    std::fs::copy(&result, output).map_err(|_| "Cannot collect presentation output")?;
    Ok(())
}
