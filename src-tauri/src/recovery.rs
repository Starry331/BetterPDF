//! Crash recovery contains only the latest committed immutable file per session.
//! Never store the original path, password or room credentials.
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};
const ERROR: &str = "Cannot confirm autosave. Keep the document open and save a copy.";
fn valid(key: &str) -> bool {
    let Some((id, ext)) = key.split_once('.') else {
        return false;
    };
    matches!(ext, "pdf" | "docx" | "xlsx" | "pptx")
        && uuid::Uuid::parse_str(id).is_ok_and(|uuid| uuid.to_string() == id)
}
pub(crate) fn sync_directory(path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    fs::File::open(path)
        .and_then(|dir| dir.sync_all())
        .map_err(|_| ERROR)?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

// Reject Windows junctions and other reparse points as well as symlinks.
pub(crate) fn plain(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    !meta.file_type().is_symlink()
}

pub(crate) fn directory(root: &Path) -> Result<(), String> {
    let mut d = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        d.mode(0o700);
    }
    d.recursive(true).create(root).map_err(|_| ERROR)?;
    if !fs::symlink_metadata(root).is_ok_and(|m| m.is_dir() && plain(&m)) {
        return Err(ERROR.into());
    }
    Ok(())
}
pub fn file(root: &Path, key: &str) -> Result<PathBuf, String> {
    directory(root)?;
    if !valid(key) || !fs::symlink_metadata(root.join(key)).is_ok_and(|m| m.is_file() && plain(&m))
    {
        return Err("Recovery unavailable".into());
    }
    Ok(root.join(key))
}
pub fn put(root: &Path, key: &str, source: &Path) -> Result<(), String> {
    if !valid(key) || !fs::symlink_metadata(source).is_ok_and(|m| m.is_file() && plain(&m)) {
        return Err(ERROR.into());
    }
    directory(root)?;
    // A POSIX rename between hard links to the same file is a no-op. Avoid
    // leaving a hidden staging link, or re-syncing the same immutable data.
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let Ok(saved) = fs::symlink_metadata(root.join(key)) {
            let current = fs::symlink_metadata(source).map_err(|_| ERROR)?;
            if saved.is_file() && saved.dev() == current.dev() && saved.ino() == current.ino() {
                return sync_directory(root);
            }
        }
    }
    // Stage a link to a private immutable version. Fall back to copying on
    // filesystems without hard links. TempPath::persist replaces atomically.
    let stage = tempfile::Builder::new()
        .prefix(".saving")
        .tempfile_in(root)
        .map_err(|_| ERROR)?
        .into_temp_path();
    fs::remove_file(&stage).map_err(|_| ERROR)?;
    if fs::hard_link(source, &stage).is_err() {
        let mut input = fs::File::open(source).map_err(|_| ERROR)?;
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut out = options.open(&stage).map_err(|_| ERROR)?;
        if std::io::copy(&mut input, &mut out).map_err(|_| ERROR)?
            != input.metadata().map_err(|_| ERROR)?.len()
        {
            return Err(ERROR.into());
        }
    }
    fs::OpenOptions::new()
        .write(true)
        .open(&stage)
        .and_then(|f| f.sync_all())
        .map_err(|_| ERROR)?;
    stage.persist(root.join(key)).map_err(|_| ERROR)?;
    sync_directory(root)
}
pub fn remove(root: &Path, key: &str) -> Result<(), String> {
    if !valid(key) {
        return Err("Invalid recovery ID".into());
    }
    directory(root)?;
    match fs::remove_file(root.join(key)) {
        Ok(()) => sync_directory(root),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        _ => Err("Cannot delete recovery".into()),
    }
}
pub fn list(root: &Path) -> Result<Vec<Value>, String> {
    directory(root)?;
    let mut entries = vec![];
    for node in fs::read_dir(root).map_err(|_| ERROR)?.flatten() {
        let key = node.file_name().to_string_lossy().into_owned();
        if !valid(&key) {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(node.path()) else {
            continue;
        };
        if !meta.is_file() || !plain(&meta) {
            continue;
        }
        let time = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .unwrap_or_default()
            .as_secs();
        entries.push(json!({"key":key,"modified":time,"bytes":meta.len()}));
    }
    entries.sort_by_key(|v| std::cmp::Reverse(v["modified"].as_u64()));
    Ok(entries)
}
#[test]
fn restart_failure_cleanup_and_path_boundaries() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("restore");
    let key = format!("{}.pdf", uuid::Uuid::new_v4());
    let path = dir.path().join("tmp.pdf");
    for value in [b"one", b"two"] {
        fs::write(&path, value).unwrap();
        put(&root, &key, &path).unwrap();
        fs::remove_file(&path).unwrap();
        assert_eq!(list(&root).unwrap().len(), 1);
        assert_eq!(fs::read(file(&root, &key).unwrap()).unwrap(), value);
    }
    assert!(put(&root, &key, &path).is_err());
    assert_eq!(fs::read(file(&root, &key).unwrap()).unwrap(), b"two");
    assert!(file(&root, "../tmp.pdf").is_err());
    assert!(remove(&root, "../tmp.pdf").is_err());
    remove(&root, &key).unwrap();
    assert!(list(&root).unwrap().is_empty());
}
