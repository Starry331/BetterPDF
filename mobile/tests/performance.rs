#![cfg(all(feature = "pdf", feature = "lan"))]
//! Compare release builds on one host using the same input. No network outside loopback.
use bpdf_core::fresh_cancel;
use bpdf_mobile::{
    lan::{Client, Host},
    pdf::Document,
};
use std::{path::PathBuf, sync::Arc, time::Instant};

mod common;
use common::measure;

#[test]
#[ignore = "generate 100 pages with the bundled CLI"]
fn cold_search() -> Result<(), String> {
    let tmp = tempfile::tempdir().unwrap();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let file = tmp.path().join("hundred.pdf");
    let script = tmp.path().join("hundred.js");
    let js = std::fs::read_to_string(root.join("tests/fixtures.js"))
        .unwrap()
        .replace("p<3;", "p<100;");
    std::fs::write(&script, js).unwrap();
    assert!(
        std::process::Command::new(root.join("src-tauri/resources/runtime/bin/mutool"))
            .arg("run")
            .arg(script)
            .arg(&file)
            .status()
            .unwrap()
            .success()
    );
    let stop = fresh_cancel();
    for mode in ["page-loop", "single-open"] {
        let mut inputs = vec![];
        for _ in 0..7 {
            inputs.push(Document::import(&file, "", tmp.path())?);
        }
        measure(mode, inputs.len(), |i| {
            let doc = &inputs[i];
            assert_eq!(doc.info().1, 100);
            if mode == "page-loop" {
                let mut hit = None;
                for page in 0..100 {
                    if doc
                        .text(0, page, &stop)?
                        .lines()
                        .any(|line| line.to_lowercase().contains("page 100"))
                    {
                        hit = Some(page);
                        break;
                    }
                }
                assert_eq!(hit, Some(99))
            } else {
                assert_eq!(doc.find(0, 0, false, "page 100", &stop)?.unwrap().0, 99)
            }
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
#[ignore = "run scripts/large-stress-fixture.py first"]
fn large_interrupted_scan_and_reconnect() -> Result<(), String> {
    use sha2::{Digest, Sha256};
    use std::{fs::File, sync::atomic::Ordering, thread, time::Duration};
    let file =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../work/stress/1000-pages-200MB.pdf");
    let hash = || {
        let mut h = Sha256::new();
        std::io::copy(&mut File::open(&file).unwrap(), &mut h).unwrap();
        h.finalize()
    };
    let before = hash();
    let tmp = tempfile::tempdir().unwrap();
    let doc = Arc::new(Document::import(&file, "", tmp.path())?);
    assert_eq!(doc.info(), (0, 1000));
    let (tx, rx) = std::sync::mpsc::channel();
    let scan = doc.clone();
    let stop = fresh_cancel();
    let token = stop.clone();
    let job = thread::spawn(move || {
        tx.send(()).unwrap();
        scan.find(0, 0, false, "missing", &token)
    });
    rx.recv().unwrap();
    thread::sleep(Duration::from_millis(5));
    let t = Instant::now();
    stop.store(true, Ordering::Release);
    let result = job.join().unwrap();
    println!(
        "interruption {:?}, elapsed after signal {:?}",
        result,
        t.elapsed()
    );
    assert!(t.elapsed() < Duration::from_secs(2));
    match result {
        Ok(None) => (),
        Err(e) if e == "CANCELLED" => (),
        _ => panic!("Unexpected search result"),
    };
    let stop = fresh_cancel();
    measure("large-render", 12, |i| {
        let bytes = doc.render(0, (i * 499 % 1000) as u32, 1.0, &stop)?;
        assert!(bytes.starts_with(b"\x89PNG"));
        Ok(())
    })?;
    let host = Host::listen(doc.clone(), "127.0.0.1:0".parse().unwrap())?;
    let mut client = Client::new(&host.invitation)?;
    let t = Instant::now();
    let first = client.exchange(None, tmp.path())?.unwrap();
    println!("initial 200 MB snapshot {:?}", t.elapsed());
    assert_eq!(
        std::fs::metadata(&first.path).unwrap().len(),
        std::fs::metadata(&file).unwrap().len()
    );
    client.accepted(first.revision);
    measure("large-sync", 15, |_| {
        assert!(client.exchange(None, tmp.path())?.is_none());
        Ok(())
    })?;
    drop(host);
    assert!(client.exchange(None, tmp.path()).is_err());
    assert_eq!(client.revision, Some(0));
    let local = Document::import(&first.path, "", tmp.path())?;
    assert_eq!(local.info(), (0, 1000));
    assert_eq!(
        local.render(0, 999, 0.5, &stop)?,
        doc.render(0, 999, 0.5, &stop)?
    );
    assert_eq!(hash(), before);
    Ok(())
}
