#![cfg(all(feature = "pdf", feature = "lan"))]
use bpdf_core::fresh_cancel;
use bpdf_mobile::{
    lan::{Client, Host},
    office,
    pdf::Document,
};
use serde_json::json;
use std::{
    fs,
    path::PathBuf,
    sync::{atomic::Ordering, Arc},
};

#[test]
fn pdf_versions_and_lan() -> Result<(), String> {
    let tmp = tempfile::tempdir().unwrap();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let path = tmp.path().join("中文.pdf");
    let status = std::process::Command::new(root.join("src-tauri/resources/runtime/bin/mutool"))
        .arg("run")
        .arg(root.join("tests/fixtures.js"))
        .arg(&path)
        .status()
        .unwrap();
    assert!(status.success());
    let original = fs::read(&path).unwrap();
    let cancel = fresh_cancel();
    let doc = Arc::new(Document::import(&path, "", tmp.path())?);
    assert_eq!(doc.info(), (0, 3));
    let before = doc.copy(0)?;
    assert!(doc.text(0, 0, &cancel)?.contains("Notebook"));
    assert!(doc.render(0, 0, 1.0, &cancel)?.starts_with(b"\x89PNG"));
    assert!(doc.render(0, 0, 4., &cancel).is_err());
    for (kind, n) in [
        ("extract", 1),
        ("delete", 2),
        ("rotate", 3),
        ("repair", 3),
        ("compress", 3),
        ("flatten", 3),
    ] {
        let output = doc.export(0, 0, kind, &cancel)?;
        assert_eq!(Document::import(&output, "", tmp.path())?.info().1, n);
    }
    let locked = doc.protect(0, "test123", &cancel)?;
    assert!(Document::import(&locked, "wrong", tmp.path()).is_err());
    let encrypted = Document::import(&locked, "test123", tmp.path())?;
    let plain = encrypted.export(0, 0, "unlock", &cancel)?;
    assert_eq!(Document::import(&plain, "", tmp.path())?.info(), (0, 3));
    for kind in [
        "to_docx", "to_xlsx", "to_pptx", "to_txt", "to_md", "to_epub",
    ] {
        let (p, _) = doc.reconstruct(0, kind, &cancel)?;
        if office::supported(&p) {
            let items = office::page(&p, 0, "", "")?.items;
            let item = items
                .iter()
                .find(|i| i.text.contains("Notebook") && i.editable)
                .expect(kind);
            let output = tmp.path().join(format!("result.{}", office::format(&p)));
            office::edit(&p, &output, item.id, "中文测试", "text", &json!({}))?;
            assert!(office::page(&output, 0, "", "")?
                .items
                .iter()
                .any(|i| i.text.contains("中文测试")));
        } else {
            assert!(fs::metadata(p).unwrap().len() > 50);
        }
    }
    let host = Host::listen(doc.clone(), "127.0.0.1:0".parse().unwrap())?;
    let mut guest = Client::new(&host.invitation)?;
    let snap = guest.exchange(None, tmp.path())?.unwrap();
    guest.accepted(snap.revision);
    assert!(guest.exchange(None, tmp.path())?.is_none());
    let note = json!({"kind":"note","page":0,"rect":[50,50,68,68],"text":"Hello"});
    let edited = guest
        .exchange(Some((note.clone(), 0)), tmp.path())?
        .unwrap();
    assert_eq!(edited.revision, 1);
    guest.accepted(1);
    assert!(guest.exchange(Some((note, 0)), tmp.path()).is_err());
    assert!(guest.draft.is_some());
    assert_eq!(doc.info(), (1, 3));
    assert!(doc.text(0, 0, &cancel).is_err());
    assert_eq!(fs::read(&*before).unwrap(), original);
    assert_ne!(fs::read(edited.path).unwrap(), original);
    cancel.store(true, Ordering::Release);
    assert!(doc.note(1, 0, "draft", [5., 5.], &cancel).is_err());
    assert_eq!(doc.info(), (1, 3));
    assert_eq!(fs::read(path).unwrap(), original);
    Ok(())
}

#[test]
fn cancelled_and_invalid_requests_preserve_the_pdf() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let path = dir.path().join("original.pdf");
    assert!(
        std::process::Command::new(root.join("src-tauri/resources/runtime/bin/mutool"))
            .arg("run")
            .arg(root.join("tests/fixtures.js"))
            .arg(&path)
            .status()
            .unwrap()
            .success()
    );
    let bytes = fs::read(&path).unwrap();
    let doc = Document::import(&path, "", dir.path())?;
    let cancelled = fresh_cancel();
    cancelled.store(true, Ordering::Release);
    let ready = fresh_cancel();
    let bad = dir.path().join("bad.pdf");
    fs::write(&bad, b"invalid").unwrap();
    for (rev, stop) in [(0, &cancelled), (99, &ready)] {
        for kind in [
            "rotate", "extract", "delete", "flatten", "repair", "unlock", "compress", "light",
            "balanced", "strong", "tiny", "ocr", "pdfa", "reverse", "crop", "gray", "raster",
        ] {
            assert!(doc.export(rev, 0, kind, stop).is_err(), "{kind}");
        }
        for kind in [
            "to_docx", "to_pptx", "to_xlsx", "to_epub", "to_md", "to_txt",
        ] {
            assert!(doc.reconstruct(rev, kind, stop).is_err(), "{kind}");
        }
        assert!(doc.render(rev, 0, 1., stop).is_err());
        assert!(doc.merge(rev, &path, stop).is_err());
        assert!(doc.split(rev, stop).is_err());
        assert!(doc.note(rev, 0, "check", [40., 40.], stop).is_err());
        assert!(doc.text(rev, 0, stop).is_err());
        assert!(doc.widget(rev, 0, 0, "changed", stop).is_err());
        assert!(doc.protect(rev, "abc", stop).is_err());
    }
    assert!(doc.merge(0, &bad, &ready).is_err());
    assert!(doc.export(0, 3, "extract", &ready).is_err());
    assert!(doc.protect(0, "", &ready).is_err());
    assert!(doc.widget(0, 0, 999, "unauthorized", &ready).is_err());
    let page = doc.export(0, 0, "extract", &ready)?;
    let single = Document::import(&page, "", dir.path())?;
    assert!(single.export(0, 0, "delete", &ready).is_err());
    assert_eq!(doc.info(), (0, 3));
    assert_eq!(fs::read(&*doc.copy(0)?).unwrap(), bytes);
    assert_eq!(fs::read(&path).unwrap(), bytes);
    Ok(())
}

#[test]
fn scan_export_is_editable() -> Result<(), String> {
    let tmp = tempfile::tempdir().unwrap();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let path = tmp.path().join("source.pdf");
    let tool = root.join("src-tauri/resources/runtime/bin/mutool");
    assert!(std::process::Command::new(&tool)
        .arg("run")
        .arg(root.join("tests/fixtures.js"))
        .arg(&path)
        .status()
        .unwrap()
        .success());
    let cancel = fresh_cancel();
    let doc = Document::import(&path, "", tmp.path())?;
    let first = doc.export(0, 0, "extract", &cancel)?;
    let single = Document::import(&first, "", tmp.path())?;
    let source = single.export(0, 0, "raster", &cancel)?;
    let scan = Document::import(&source, "", tmp.path())?;
    assert!(scan.text(0, 0, &cancel)?.trim().is_empty());
    for language in ["eng,compression=none", "not-a-model"] {
        assert!(scan
            .configured(0, 0, "ocr", &json!({"language":language}), &cancel)
            .is_err());
    }
    let searchable = scan.export(0, 0, "ocr", &cancel)?;
    assert!(Document::import(&searchable, "", tmp.path())?
        .text(0, 0, &cancel)?
        .contains("Notebook"));
    for kind in ["to_docx", "to_xlsx", "to_pptx"] {
        let (out, warnings) = scan.reconstruct(0, kind, &cancel)?;
        assert!(warnings.iter().any(|w| w.contains("识别")));
        let items = office::page(&out, 0, "", "")?.items;
        assert!(
            items
                .iter()
                .any(|i| i.editable && i.text.contains("Notebook")),
            "{kind}"
        );
    }
    Ok(())
}

#[test]
fn archival_pages_retain_text_and_count() -> Result<(), String> {
    let tmp = tempfile::tempdir().unwrap();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let path = tmp.path().join("source.pdf");
    assert!(
        std::process::Command::new(root.join("src-tauri/resources/runtime/bin/mutool"))
            .arg("run")
            .arg(root.join("tests/fixtures.js"))
            .arg(&path)
            .status()
            .unwrap()
            .success()
    );
    let cancel = fresh_cancel();
    let doc = Document::import(&path, "", tmp.path())?;
    let out = doc.export(0, 0, "pdfa", &cancel)?;
    let reopened = Document::import(&out, "", tmp.path())?;
    assert_eq!(reopened.info().1, 3);
    assert!(reopened.text(0, 0, &cancel)?.contains("Notebook"));
    let verifier = root.join("work/verapdf/install/verapdf");
    if verifier.is_file() {
        let result = std::process::Command::new(verifier)
            .args(["--flavour", "2b", "--format", "text"])
            .arg(&*out)
            .output()
            .unwrap();
        let log = String::from_utf8_lossy(&result.stdout);
        assert!(result.status.success() && log.starts_with("PASS"), "{log}");
    }
    Ok(())
}

#[test]
fn edit_pdf_line_on_one_page() -> Result<(), String> {
    let tmp = tempfile::tempdir().unwrap();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let path = tmp.path().join("sample.pdf");
    assert!(
        std::process::Command::new(root.join("src-tauri/resources/runtime/bin/mutool"))
            .arg("run")
            .arg(root.join("tests/fixtures.js"))
            .arg(&path)
            .status()
            .unwrap()
            .success()
    );
    let cancel = fresh_cancel();
    let doc = Document::import(&path, "", tmp.path())?;
    let source = fs::read(&path).unwrap();
    let original = doc.render(0, 1, 1., &cancel)?;
    let objects = doc.objects(0, 0, &cancel)?;
    let line = objects
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["text"] == "Original editable sentence.")
        .unwrap();
    assert!(Arc::ptr_eq(&objects, &doc.objects(0, 0, &cancel)?));
    let bounds = line["box"].as_array().unwrap();
    assert_eq!(bounds.len(), 4);
    assert!(bounds.iter().all(|v| v.as_u64().is_some_and(|n| n <= 1_000_000)));
    assert!(bounds[0].as_u64() < bounds[2].as_u64());
    let mut change = json!({"kind":"text","id":line["id"],"text":"修订版本 2026","size":12});
    doc.edit_object(0, 0, &change, &cancel)?;
    let edited = doc.text(1, 0, &cancel)?;
    assert!(edited.contains("修订版本 2026") && !edited.contains("Original editable"));
    assert_eq!(original, doc.render(1, 1, 1., &cancel)?);
    assert!(doc.edit_object(0, 0, &change, &cancel).is_err());
    assert!(doc.objects(0, 0, &cancel).is_err());
    let changed = doc.objects(1, 0, &cancel)?;
    assert!(!Arc::ptr_eq(&objects, &changed));
    let objects = changed;
    change["id"] = objects
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["text"] == "修订版本 2026")
        .unwrap()["id"]
        .clone();
    change["delete"] = json!(true);
    doc.edit_object(1, 0, &change, &cancel)?;
    assert!(!doc.text(2, 0, &cancel)?.contains("修订版本"));
    assert_eq!(source, fs::read(path).unwrap());
    Ok(())
}

#[test]
fn shared_image_edits_are_local() -> Result<(), String> {
    let tmp = tempfile::tempdir().unwrap();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let path = tmp.path().join("pictures.pdf");
    let make = tmp.path().join("pictures.js");
    fs::write(&make,r#"var d=new PDFDocument(),image=d.addImage(new Image(scriptArgs[0]));
        for(var i=0;i<2;i++)d.insertPage(-1,d.addPage([0,0,420,420],0,{XObject:{Pic:image}},'q 160 0 0 160 50 100 cm /Pic Do Q'));
        d.save(scriptArgs[1]);"#).unwrap();
    assert!(
        std::process::Command::new(root.join("src-tauri/resources/runtime/bin/mutool"))
            .arg("run")
            .arg(make)
            .arg(root.join("src-tauri/icons/icon.png"))
            .arg(&path)
            .status()
            .unwrap()
            .success()
    );
    let cancel = fresh_cancel();
    let doc = Document::import(&path, "", tmp.path())?;
    let before = doc.render(0, 0, 1., &cancel)?;
    let cover = tmp.path().join("替换.png");
    fs::write(&cover, &before).unwrap();
    let mut prev = before.clone();
    for (idx, change) in [
        json!({"kind":"image","id":0,"dx":12,"dy":-8,"scale":0.8}),
        json!({"kind":"image","id":0,"path":cover}),
        json!({"kind":"image","id":0,"delete":true}),
    ]
    .iter()
    .enumerate()
    {
        let rev = idx as u64;
        doc.edit_object(rev, 0, change, &cancel)?;
        let after = doc.render(rev + 1, 0, 1., &cancel)?;
        assert!(prev != after);
        assert!(before == doc.render(rev + 1, 1, 1., &cancel)?);
        assert_eq!(
            doc.objects(rev + 1, 0, &cancel)?.as_array().unwrap().len(),
            usize::from(idx != 2)
        );
        prev = after;
    }
    Ok(())
}

#[test]
fn search_scan_order_and_invalidation() -> Result<(), String> {
    let tmp = tempfile::tempdir().unwrap();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let input = tmp.path().join("input.pdf");
    assert!(
        std::process::Command::new(root.join("src-tauri/resources/runtime/bin/mutool"))
            .arg("run")
            .arg(root.join("tests/fixtures.js"))
            .arg(&input)
            .status()
            .unwrap()
            .success()
    );
    let doc = Document::import(&input, "", tmp.path())?;
    let cancel = fresh_cancel();
    assert_eq!(doc.find(0, 1, false, "pAge 1", &cancel)?.unwrap().0, 0);
    assert_eq!(doc.find(0, 0, true, "PAGE 3", &cancel)?.unwrap().0, 2);
    assert!(doc.find(0, 0, false, "missing", &cancel)?.is_none());
    for (kind, expected) in [
        ("odd", vec![1, 3]),
        ("even", vec![2]),
        ("duplex", vec![1, 3, 2]),
        ("reverse", vec![3, 2, 1]),
    ] {
        let output = doc.configured(0, 0, kind, &json!({}), &cancel)?;
        let check = Document::import(&output, "", tmp.path())?;
        assert_eq!(check.info().1, expected.len() as u32);
        for (i, num) in expected.iter().enumerate() {
            assert!(check
                .text(0, i as u32, &cancel)?
                .contains(&format!("Page {num}")));
        }
    }
    let before = doc.render(0, 0, 1.0, &cancel)?;
    doc.note(0, 0, "saved note", [40., 70.], &cancel)?;
    assert!(doc.find(0, 0, false, "page", &cancel).is_err());
    assert!(doc.render(0, 0, 1.0, &cancel).is_err());
    assert_ne!(doc.render(1, 0, 1.0, &cancel)?, before);
    cancel.store(true, Ordering::Release);
    assert_eq!(
        doc.find(1, 0, false, "page", &cancel).unwrap_err(),
        "CANCELLED"
    );
    Ok(())
}

#[test]
fn parallel_search_visits_wrapped_pages_in_reading_order() -> Result<(), String> {
    use bpdf_core::search::Query;
    let tmp = tempfile::tempdir().unwrap();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let script = tmp.path().join("search.js");
    let input = tmp.path().join("search.pdf");
    // Uneven lane lengths; the nearest hit is not always in the fastest lane.
    fs::write(
        &script,
        r#"
        var d=new PDFDocument(), font=d.addSimpleFont(new Font("Helvetica"));
        for (var i=0; i<103; i++){
            var label=(i===2||i===100)?"document":"other";
            d.insertPage(-1,d.addPage([0,0,500,400],0,{Font:{F:font}},
                "BT /F 20 Tf 30 300 Td ("+label+" index_"+i+"!) Tj ET"));
        }
        d.save(scriptArgs[0],"compress");
    "#,
    )
    .unwrap();
    assert!(
        std::process::Command::new(root.join("src-tauri/resources/runtime/bin/mutool"))
            .arg("run")
            .arg(script)
            .arg(&input)
            .status()
            .unwrap()
            .success()
    );
    let query = Query::new("docum3nt", true)?;
    let cancel = fresh_cancel();
    for (start, backward, expected) in [
        (0, false, 2),
        (0, true, 100),
        (3, false, 100),
        (99, true, 2),
    ] {
        let doc = Document::import(&input, "", tmp.path())?;
        let (page, line) = doc.search(0, start, backward, &query, &cancel)?.unwrap();
        assert_eq!(page, expected);
        assert!(line.contains("document"));
        assert!(doc.find(0, start, backward, "docum3nt", &cancel)?.is_none());
        for index in 0..103 {
            let phrase = format!("index_{index}!");
            assert_eq!(
                doc.find(0, start, backward, &phrase, &cancel)?.unwrap().0,
                index
            );
        }
    }
    Ok(())
}
