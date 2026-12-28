use std::path::PathBuf;
fn main() {
    if std::env::var_os("CARGO_FEATURE_PDF").is_none() {
        return;
    }
    println!("cargo:rerun-if-env-changed=BPDF_MUPDF_ROOT");
    println!("cargo:rerun-if-env-changed=BPDF_MUPDF_LIB");
    let base = PathBuf::from(
        std::env::var_os("BPDF_MUPDF_ROOT").expect("Run python3 scripts/mobile-engine.py first"),
    );
    let libs = std::env::var_os("BPDF_MUPDF_LIB")
        .map(PathBuf::from)
        .unwrap_or_else(|| base.join("build/release"));
    println!("cargo:rerun-if-changed=native/pdf.c");
    println!("cargo:rerun-if-changed=native/search.h");
    println!("cargo:rerun-if-changed=native/scan.h");
    println!("cargo:rerun-if-changed=native/objects.h");
    println!("cargo:rerun-if-changed=native/archive.h");
    println!("cargo:rerun-if-changed=native/tools.h");
    println!("cargo:rerun-if-changed=../native/reader.c");
    println!("cargo:rerun-if-changed=native/recognize.h");
    cc::Build::new()
        .file("native/pdf.c")
        .include(base.join("include"))
        .include(base.join("thirdparty/tesseract/include"))
        .include(base.join("source/fitz"))
        .define("FZ_ENABLE_JS", "0")
        .compile("bpdf-mobile-reader");
    println!("cargo:rustc-link-search=native={}", libs.display());
    for lib in ["mupdf", "mupdf-third"] {
        println!("cargo:rerun-if-changed={}/lib{lib}.a", libs.display());
        println!("cargo:rustc-link-lib=static={lib}");
    }
    println!("cargo:rustc-link-lib=c++");
}
