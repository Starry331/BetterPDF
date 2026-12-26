#![cfg(all(feature = "pdf", feature = "lan"))]
//! Compare release builds on one host using the same input. No network outside loopback.
use bpdf_core::fresh_cancel;
use bpdf_mobile::{
    lan::{Client, Host},
    pdf::Document,
};
use serde_json::json;
use std::{hint::black_box, path::PathBuf, sync::Arc};

mod common;
use common::measure;

#[test]
#[ignore = "release benchmark with local MuPDF fixtures"]
fn repeat_and_roundtrip() -> Result<(), String> {
    let tmp = tempfile::tempdir().unwrap();
    let file = std::env::var_os("BPDF_PERF_INPUT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../work/mobile-build/fixtures/bpdf-ui-sample.pdf")
        });
    let stop = fresh_cancel();
    let doc = Arc::new(Document::import(&file, "", tmp.path())?);
    let pages = doc.info().1.min(3);
    for pass in ["first", "repeat"] {
        let n = if pass == "first" { pages as usize } else { 30 };
        measure(&format!("text-{pass}"), n, |i| {
            assert!(!black_box(doc.text(0, i as u32 % pages, &stop)?).is_empty());
            Ok(())
        })?;
        measure(&format!("render-{pass}"), n, |i| {
            assert!(black_box(doc.render(0, i as u32 % pages, 1.5, &stop)?).starts_with(b"\x89PNG"));
            Ok(())
        })?;
    }
    let host = Host::listen(doc.clone(), "127.0.0.1:0".parse().unwrap())?;
    let mut peer = Client::new(&host.invitation)?;
    let snapshot = peer.exchange(None, tmp.path())?.unwrap();
    peer.accepted(snapshot.revision);
    measure("sync-unchanged", 12, |_| {
        assert!(peer.exchange(None, tmp.path())?.is_none());
        Ok(())
    })?;
    let second = Host::listen(doc.clone(), "127.0.0.1:0".parse().unwrap())?;
    let mut peer = Client::new(&second.invitation)?;
    let snapshot = peer.exchange(None, tmp.path())?.unwrap();
    peer.accepted(snapshot.revision);
    measure("edit-with-snapshot", 12, |i| {
        let note = json!({"kind":"note","page":0,"rect":[50,50,68,68],"text":format!("note {i}")});
        let result = peer.exchange(Some((note, i as u64)), tmp.path())?.unwrap();
        assert_eq!(result.revision, i as u64 + 1);
        peer.accepted(result.revision);
        Ok(())
    })
}
