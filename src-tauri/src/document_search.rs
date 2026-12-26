//! Desktop search keeps document parsing inside the isolated worker. Only
//! bounded batches of text cross the process boundary for fuzzy matching.
use crate::{
    documents::{Session, Snapshot},
    engine::Engine,
};
use bpdf_core::{operations::Operation, search::Query};
use parking_lot::Mutex;
use serde_json::{json, Value};

pub fn run(
    engine: &Engine,
    session: &Mutex<Session>,
    operation: &Operation,
    revision: Option<u64>,
    raw: &str,
    fuzzy: bool,
) -> Result<Value, String> {
    let query = Query::new(raw, fuzzy)?;
    let key = json!(["search", fuzzy, raw]).to_string();
    operation.check()?;
    let revision = revision.unwrap_or_else(|| session.lock().view.revision);
    let cached = session.lock().cached(Some(revision), &key);
    let result = if let Some(bytes) = cached {
        serde_json::from_slice(&bytes).map_err(|_| "Invalid cached search")?
    } else {
        let snapshot = session.lock().snapshot(Some(revision))?;
        let data = if fuzzy {
            find_pages(engine, session, operation, &snapshot, &query)?
        } else {
            // Preserve native coordinates and line-break handling in exact mode.
            engine.request(
                json!({"action":"search", "input":snapshot.path,
                "password":snapshot.password,"query":raw.trim()}),
                &operation.cancel,
            )?
        };
        operation.check()?;
        if let Ok(bytes) = serde_json::to_vec(&data) {
            session.lock().remember(revision, key, bytes);
        }
        data
    };
    operation.check()?;
    if session.lock().view.revision != revision {
        return Err("STALE_REVISION: document changed".into());
    }
    Ok(result)
}

fn find_pages(
    engine: &Engine,
    session: &Mutex<Session>,
    operation: &Operation,
    snapshot: &Snapshot,
    query: &Query,
) -> Result<Value, String> {
    let revision = snapshot.view.revision;
    let mut page = 0;
    let mut hits = Vec::new();
    while page < snapshot.view.pages {
        operation.check()?;
        let key = format!("search-text-{page}");
        let cached = session.lock().cached(Some(revision), &key);
        let lines: Value = if let Some(bytes) = cached {
            serde_json::from_slice(&bytes).map_err(|_| "Invalid cached text")?
        } else {
            let data = engine.request(
                json!({"action":"search_text","input":snapshot.path,
                "password":snapshot.password,"start":page}),
                &operation.cancel,
            )?;
            operation.check()?;
            if let Ok(bytes) = serde_json::to_vec(&data) {
                session.lock().remember(revision, key, bytes);
            }
            data
        };
        let batch = lines.as_array().ok_or("Invalid search response")?;
        if batch.is_empty() || batch.len() > (snapshot.view.pages - page).min(256) {
            return Err("Incomplete page text".into());
        }
        for text in batch {
            operation.check()?;
            if let Some(snippet) = query.first_line(text.as_str().ok_or("Invalid page text")?) {
                hits.push(json!({"page":page, "snippet":snippet,"quads":[]}));
            }
            page += 1;
        }
    }
    Ok(Value::Array(hits))
}

#[test]
#[ignore = "requires bundled runtime"]
fn search_batches_preserve_pages_and_modes() {
    use std::path::PathBuf;
    let engine = Engine::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources"));
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("测试.pdf");
    engine
        .request(
            json!({"action":"fixture","output":source,"pages":259}),
            &crate::fresh_cancel(),
        )
        .unwrap();
    let session = Mutex::new(Session::open(&engine, temp.path(), &source, String::new()).unwrap());
    let ops = bpdf_core::operations::Operations::default();
    ops.open("doc");
    let op = ops.begin("doc", None).unwrap();
    let search = |s: &str, fuzzy| run(&engine, &session, &op, None, s, fuzzy);
    assert_eq!(search("documentz", false).unwrap(), json!([]));
    let hits = search("documentz", true).unwrap();
    assert_eq!(hits.as_array().unwrap().len(), 259);
    assert_eq!(hits[258]["page"], 258);
    assert!(hits[258]["snippet"].as_str().unwrap().contains("documents"));
    assert_eq!(search("Ｄｏｃｕｍｅｎｔｓ", true).unwrap(), hits);
    assert!(run(&engine, &session, &op, Some(800), "documentz", true).is_err());
    ops.cancel(&op.id);
    assert!(search("documentz", true).is_err());
}
