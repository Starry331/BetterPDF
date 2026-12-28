// SPDX-License-Identifier: AGPL-3.0-only
//! Pending input is separate from committed versions, history and LAN outboxes.
use crate::recovery::{directory, plain, sync_directory};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::Path};

const STORAGE: &str = "无法保存输入，请检查设备空间。";
static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn digest(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

pub fn run(root: &Path, source: &str, q: &Value) -> Result<Value, String> {
    let _guard = LOCK.lock().map_err(|_| STORAGE)?;
    directory(root)?;
    let folder = root.join("typing");
    directory(&folder)?;
    if q["action"] == "stats" {
        let (mut drafts, mut bytes) = (0, 0u64);
        for entry in fs::read_dir(&folder).map_err(|_| STORAGE)? {
            let entry = entry.map_err(|_| STORAGE)?;
            let path = entry.path();
            let meta = fs::symlink_metadata(&path).map_err(|_| STORAGE)?;
            if !plain(&meta) { continue }
            match path.extension().and_then(|s| s.to_str()) {
                Some("draft") => drafts += 1,
                Some("link") => (),
                _ => continue,
            }
            bytes = bytes.saturating_add(meta.len());
        }
        let entries = crate::recovery::list(root)?;
        let recovery = entries.iter().filter_map(|e| e["bytes"].as_u64()).sum::<u64>();
        return Ok(json!({"drafts":drafts,"draftBytes":bytes,"recoveries":entries.len(),"recoveryBytes":recovery}));
    }
    if q["action"] == "clear" {
        for entry in fs::read_dir(&folder).map_err(|_| STORAGE)? {
            let path = entry.map_err(|_| STORAGE)?.path();
            if path
                .extension()
                .is_some_and(|s| s == "draft" || s == "link")
            {
                fs::remove_file(path).map_err(|_| STORAGE)?;
            }
        }
        return Ok(json!({}));
    }
    let location = q["location"]
        .as_str()
        .filter(|x| !x.is_empty() && x.len() <= 4096)
        .ok_or("Invalid location")?;
    if source.is_empty() {
        return Err("本次编辑不保留本地输入".into());
    }
    // The source picker and the crash-recovery list name the same document
    // differently. Persist just its digest, never a path or provider URI.
    let mut identity = digest(source);
    if let Some(session) = q["session"]
        .as_str()
        .filter(|s| uuid::Uuid::parse_str(s).is_ok())
    {
        let link = folder.join(format!("{}.link", digest(session)));
        if source == session {
            if fs::symlink_metadata(&link).is_ok_and(|m| plain(&m) && m.is_file() && m.len() == 64)
            {
                let key = fs::read_to_string(link).map_err(|_| STORAGE)?;
                if key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit()) {
                    identity = key
                }
            }
        } else if q["action"] == "save" && !link.exists() {
            let mut temp = tempfile::NamedTempFile::new_in(&folder).map_err(|_| STORAGE)?;
            temp.write_all(identity.as_bytes()).map_err(|_| STORAGE)?;
            temp.persist_noclobber(link).map_err(|_| STORAGE)?;
        }
    }
    let path = folder.join(format!(
        "{}.draft",
        digest(&json!([identity, location]).to_string())
    ));
    let revision = q["revision"].as_u64().ok_or("Missing revision")?;
    let base = digest(q["original"].as_str().unwrap_or(""));
    let current = match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Ok(m) if m.is_file() && plain(&m) && m.len() <= 1024 * 1024 => Some(
            serde_json::from_slice::<Value>(&fs::read(&path).map_err(|_| STORAGE)?)
                .map_err(|_| STORAGE)?,
        ),
        _ => return Err(STORAGE.into()),
    };
    if q["action"] == "load" {
        return Ok(match current {
            Some(v) => {
                json!({"text":v["text"],"token":v["token"],"changed":v["revision"]!=revision || v["base"]!=base})
            }
            None => json!({}),
        });
    }
    if current.as_ref().and_then(|v| v["token"].as_str()) != q["token"].as_str() {
        return Err("已有更新的输入，请重新核对草稿。".into());
    }
    if q["action"] == "drop" {
        if current.is_some() {
            fs::remove_file(&path).map_err(|_| STORAGE)?;
            sync_directory(&folder)?;
        }
        return Ok(json!({}));
    }
    if q["action"] != "save" {
        return Err("Invalid operation".into());
    }
    let text = q["text"]
        .as_str()
        .filter(|s| s.len() <= 128 * 1024)
        .ok_or("输入过长，无法暂存")?;
    let token = uuid::Uuid::new_v4().to_string();
    let record = json!({"revision":revision,"base":base,"token":token,"text":text});
    let mut stage = tempfile::NamedTempFile::new_in(&folder).map_err(|_| STORAGE)?;
    stage
        .write_all(record.to_string().as_bytes())
        .map_err(|_| STORAGE)?;
    stage.as_file().sync_all().map_err(|_| STORAGE)?;
    stage.persist(&path).map_err(|_| STORAGE)?;
    sync_directory(&folder)?;
    Ok(json!({"token":token}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_and_recovery_resolve_the_same_input() {
        let dir = tempfile::tempdir().unwrap();
        let session = uuid::Uuid::new_v4().to_string();
        let mut q = json!({"action":"save","session":session,"location":"note:1","text":"test","revision":1});
        run(dir.path(), "content://provider/private", &q).unwrap();
        q["action"] = json!("load");
        assert_eq!(run(dir.path(), &session, &q).unwrap()["text"], "test");
        run(dir.path(), "", &json!({"action":"clear"})).unwrap();
        assert_eq!(run(dir.path(), &session, &q).unwrap(), json!({}));
    }
    #[test]
    fn storage_keeps_recovery_and_other_files() {
        let dir = tempfile::tempdir().unwrap();
        let run = |q: Value| super::run(dir.path(), "local", &q).unwrap();
        run(json!({"action":"save","location":"p1","text":"hello","original":"","revision":0}));
        let file = dir.path().join("typing/preserve.pdf");
        fs::write(&file,b"test").unwrap();
        crate::recovery::put(dir.path(), &format!("{}.pdf",uuid::Uuid::new_v4()),&file).unwrap();
        assert_eq!(run(json!({"action":"stats"}))["drafts"],1);
        run(json!({"action":"clear"}));
        let stats = run(json!({"action":"stats"}));
        assert_eq!(stats["draftBytes"],0);
        assert_eq!(stats["recoveryBytes"],4);
        assert!(file.is_file());
    }
    #[test]
    fn draft_is_scoped_revision_checked_and_credentials_are_never_serialized() {
        let dir = tempfile::tempdir().unwrap();
        let run = |q: &Value| super::run(dir.path(), "source", q).unwrap();
        for mode in ["note", "editObject", "word", "excel"] {
            let mut q = json!({"action":"save","location":mode,"original":"initial","revision":2,"text":"草稿","password":"secret","code":"invite"});
            let saved = run(&q);
            q["action"] = json!("load");
            assert_eq!(run(&q)["text"], "草稿");
            assert_eq!(run(&q)["changed"], false);
            assert_eq!(super::run(dir.path(), "other", &q).unwrap(), json!({}));
            q["revision"] = json!(3);
            assert_eq!(run(&q)["changed"], true);
            q["revision"] = json!(2);
            q["original"] = json!("different");
            assert_eq!(run(&q)["changed"], true);
            for e in fs::read_dir(dir.path().join("typing")).unwrap() {
                let body = fs::read_to_string(e.unwrap().path()).unwrap();
                assert!(
                    !body.contains("secret")
                        && !body.contains("invite")
                        && !body.contains("initial")
                );
            }
            q["action"] = json!("drop");
            assert!(super::run(dir.path(), "source", &q).is_err());
            q["token"] = saved["token"].clone();
            run(&q);
            q["action"] = json!("load");
            assert_eq!(run(&q), json!({}));
        }
    }
}
