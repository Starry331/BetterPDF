#if targetEnvironment(simulator) && DEBUG
  import Foundation
  import UIKit

  func runChecks() {
    guard let sub = ProcessInfo.processInfo.environment["BPDF_DIR"], sub.hasPrefix("tmp"),
      !sub.contains("/")
    else { return }
    let dir = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
      .appendingPathComponent(sub).appendingPathComponent("probe")
    func file(_ key: String) -> URL { dir.appendingPathComponent(key) }
    var checks: [String] = []
    func check(_ title: String, _ passed: Bool) throws {
      guard passed else { throw Problem(title) }
      checks.append(title)
    }
    func save(_ result: Payload, _ name: String) throws {
      let from = URL(fileURLWithPath: result["path"] as! String)
      try FileManager.default.copyItem(at: from, to: file(name))
    }
    func open(_ name: String, _ password: String = "") throws -> Payload {
      try request(["op": "open", "path": file(name).path, "password": password])
    }
    var stage = "import"
    do {
      for ext in ["docx", "xlsx"] {
        let blank = try request(["op": "create", "format": ext])
        let typed = try request(next(blank, "edit", ["id": 0, "kind": "text", "text": "新建文档验证"]))
        try save(request(next(typed, "save")), "created." + ext)
        let recoveryID = (typed["documentId"] as! String) + "." + ext
        _ = try request(next(typed,"suspend"))
        let recovered = try request(["op":"recover","key":recoveryID])
        try check("restore " + ext,(recovered["items"] as! [Payload])[0]["text"] as? String == "新建文档验证")
        _ = try request(next(recovered,"close"))
        try check("discard " + ext,(try? request(["op":"recover","key":recoveryID])) == nil)
        let saved = try open("created." + ext)
        try check("create " + ext, (saved["items"] as! [Payload])[0]["text"] as? String == "新建文档验证")
        _ = try request(next(saved, "close"))
      }
      let originalPDF = try open("sample.pdf")
      let pending = try request(next(originalPDF,"note",["text":"Recovery note"]))
      let key = (pending["documentId"] as! String) + ".pdf"
      _ = try request(next(pending,"suspend"))
      let resumed = try request(["op":"recover","key":key])
      try save(request(next(resumed,"save")),"recovered.pdf")
      try check("restore PDF",resumed["pages"] as? Int == 3)
      _ = try request(next(resumed,"close"))
      let doc = try open("sample.pdf")
      try check("pages", doc["pages"] as? Int == 3)
      let text = try request(next(doc, "text"))
      try check("text", (text["text"] as? String)?.contains("Notebook") == true)
      let image = try request(next(doc, "render"))
      try check("render", UIImage(contentsOfFile: image["path"] as! String) != nil)
      try save(request(next(doc, "png")), "page.png")
      try check("out of range", (try? request(next(doc, "render", ["page": 4]))) == nil)
      for kind in [
        "blank_page", "page_numbers", "odd", "even", "duplex", "extract", "rotate", "delete", "repair", "flatten", "reverse", "split", "gray", "raster",
        "crop", "protect", "pdfa", "to_docx",
        "to_pptx", "to_xlsx", "to_txt", "to_md", "to_epub",
      ] {
        stage = kind
        let result = try request(next(doc, "export", ["kind": kind, "password": "Test123"]))
        let ext =
          kind.hasPrefix("to_") ? String(kind.dropFirst(3)) : (kind == "split" ? "zip" : "pdf")
        try save(result, kind + "." + ext)
        checks.append(kind)
      }
      stage = "page settings"
      for (kind, options) in [
        ("resize", ["size": "A5"] as Payload), ("reorder", ["order": [2, 3, 1]]),
        ("watermark", ["text": "内部资料", "opacity": 0.35]),
      ] {
        var payload = options
        payload["kind"] = kind
        try save(request(next(doc, "export", payload)), kind + ".pdf")
        checks.append(kind)
      }
      try check(
        "reject duplicate pages",
        (try? request(next(doc, "export", ["kind": "reorder", "order": [2, 2, 1]]))) == nil)
      try check(
        "reject invalid size",
        (try? request(next(doc, "export", ["kind": "resize", "size": "bad"]))) == nil)
      try check(
        "reject empty mark",
        (try? request(next(doc, "export", ["kind": "watermark", "text": " "]))) == nil)
      try check(
        "reject absent mark",
        (try? request(next(doc, "export", ["kind": "remove_watermark", "confirmed": []]))) == nil)
      stage = "merge"
      try save(request(next(doc, "merge", ["path": file("sample.pdf").path])), "merge.pdf")
      checks.append(stage)
      stage = "form"
      let fields = try request(next(doc, "fields"))["fields"] as! [Payload]
      try check("read field", fields.first?["value"] as? String == "Alice")
      let updatedForm = try request(next(doc, "widget", ["widget": 0, "value": "Olivia"]))
      try save(request(next(updatedForm, "save")), "field.pdf")
      let form = try open("field.pdf")
      let result = try request(next(form, "fields"))["fields"] as! [Payload]
      try check("field reopened", result.first?["value"] as? String == "Olivia")
      let scan = try open("scan.pdf")
      for k in ["compress", "light", "balanced", "strong", "tiny"] {
        stage = k
        try save(request(next(scan, "export", ["kind": k])), k + ".pdf")
        checks.append(k)
      }
      stage = "ocr"
      try save(request(next(scan, "export", ["kind": "ocr"])), "ocr.pdf")
      checks.append(stage)
      for name in ["scanned", "mixed", "photo"] {
        let input = try open(name + ".pdf")
        stage = name + "-archive"
        try save(request(next(input, "export", ["kind": "pdfa"])), stage + ".pdf")
        checks.append(stage)
        for ext in ["txt", "docx", "pptx", "xlsx", "epub", "md"] {
          stage = name + "-" + ext
          let args = next(input, "export", ["kind": "to_" + ext])
          if name == "photo" && ["txt", "xlsx"].contains(ext) {
            do {
              _ = try request(args)
              throw Problem("Unexpected empty output")
            } catch { try check(stage + " no text", error.localizedDescription.contains("未找到文字")) }
          } else {
            let converted = try request(args)
            try check(
              stage,
              (converted["warnings"] as? [String])?.contains(where: { $0.contains("识别") }) == true)
            try save(converted, name + "." + ext)
          }
        }
      }
      for (ext, language) in [("png", "eng"), ("jpg", "auto")] {
        stage = "standalone " + ext + " OCR"
        let imageSource = try open("chart." + ext)
        let output = ext + "-ocr.pdf"
        try save(request(next(imageSource, "export", ["kind": "ocr", "language": language])), output)
        let imageResult = try open(output)
        try check(stage, try request(next(imageResult, "find", ["query": "Notebook"]))["page"] as? Int == 0)
      }
      for (script, model) in [("Hans", "chi_sim+eng"), ("Hant", "chi_tra+eng")] {
        stage = script + " OCR to Word"
        let doc = try open(script + ".pdf")
        try save(
          request(next(doc, "export", ["kind": "to_docx", "language": model])), script + ".docx")
        checks.append(stage)
        stage = script + " searchable PDF"
        if script == "Hant" {
          try save(request(next(doc, "export", ["kind": "ocr", "language": "auto"])), "auto-ocr.pdf")
        }
        let target = script + "-ocr.pdf"
        try save(request(next(doc, "export", ["kind": "ocr", "language": model])), target)
        let recognized = try open(target)
        let term = script == "Hans" ? "识别测试" : "識別測試"
        try check(stage, try request(next(recognized, "find", ["query": term, "fuzzy": true]))["page"] as? Int == 0)
      }
      stage = "verify watermark"
      let marked = try open("watermark.pdf")
      let marks = try request(next(marked, "marks"))["pages"] as? [Int] ?? []
      try check("marked pages", marks == [1, 2, 3])
      try check(
        "reject partial confirmation",
        (try? request(next(marked, "export", ["kind": "remove_watermark", "confirmed": [1]])))
          == nil)
      try save(
        request(next(marked, "export", ["kind": "remove_watermark", "confirmed": marks])),
        "removed.pdf")
      let cleaned = try open("removed.pdf")
      try check("remove_watermark", try request(next(cleaned, "marks"))["pages"] as? [Int] == [])
      stage = "PDF object edits"
      let source = try open("sample.pdf")
      let lines = try request(next(source, "objects"))["items"] as! [Payload]
      guard
        let line = lines.first(where: { $0["text"] as? String == "Original editable sentence." })
      else { throw Problem("line missing") }
      let changed = try request(
        next(
          source, "editObject",
          ["id": line["id"]!, "kind": "text", "text": "移动编辑 2026", "size": 12]))
      try save(request(next(changed, "save")), "content-edit.pdf")
      let reopened = try open("content-edit.pdf")
      let body = try request(next(reopened, "text"))["text"] as! String
      try check(
        "PDF text replaced", body.contains("移动编辑 2026") && !body.contains("Original editable"))
      try check(
        "PDF other page intact",
        (try request(next(reopened, "text", ["page": 1]))["text"] as! String).contains(
          "Original editable"))
      let bitmap = try open("scanned.pdf")
      let images = try request(next(bitmap, "objects"))["items"] as! [Payload]
      guard let firstImage = images.first(where: { $0["kind"] as? String == "image" }) else {
        throw Problem("Image missing")
      }
      let reduced = try request(
        next(
          bitmap, "editObject", ["id": firstImage["id"]!, "kind": "image", "scale": 0.8, "dx": 2]))
      let restoredImage = try request(next(reduced, "undo"))
      try check("image edit and undo", try request(next(restoredImage, "objects"))["items"] != nil)
      stage = "annotation"
      let fresh = try open("sample.pdf")
      try check(
        "full PDF search",
        try request(next(fresh, "find", ["query": "notebook"]))["page"] as? Int == 0)
      try check("exact rejects typo", try request(next(fresh, "find", ["query": "Noteb0ok"]))["page"] is NSNull)
      try check("fuzzy accepts typo", try request(next(fresh, "find", ["query": "Noteb0ok", "fuzzy": true]))["page"] as? Int == 0)
      let highlighted = try request(next(fresh, "highlight", ["query": "Notebook"]))
      try check(
        "repeat highlight",
        (try? request(next(highlighted, "highlight", ["query": "Notebook"]))) == nil)
      let cleared = try request(next(highlighted, "undo"))
      let restored = try request(next(cleared, "redo"))
      try check(
        "redo highlight", (try? request(next(restored, "highlight", ["query": "Notebook"]))) == nil)
      try save(request(next(restored, "save")), "highlighted.pdf")
      let reloaded = try open("highlighted.pdf")
      try check(
        "reopen highlight",
        (try? request(next(reloaded, "highlight", ["query": "Notebook"]))) == nil)
      let amended = try request(next(reloaded, "note", ["text": "Mobile note"]))
      try check("stale edit", (try? request(next(fresh, "note", ["text": "Outdated"]))) == nil)
      try save(request(next(amended, "save")), "note.pdf")
      try save(request(next(amended, "export", ["kind": "clear_reviews"])), "clear_reviews.pdf")
      checks.append("clear_reviews")
      try check("wrong password", (try? open("protect.pdf", "wrong")) == nil)
      let locked = try open("protect.pdf", "Test123")
      try save(request(next(locked, "export", ["kind": "unlock"])), "unlock.pdf")
      try check("decrypt", try open("unlock.pdf")["pages"] as? Int == 3)
      for ext in ["docx", "pptx", "xlsx"] {
        stage = "edit " + ext
        let office = try open("to_" + ext + "." + ext)
        let items = office["items"] as! [Payload]
        guard
          let target = items.first(where: {
            ($0["text"] as? String)?.contains("Notebook") == true && $0["editable"] as? Bool == true
          })
        else { throw Problem("No editable object") }
        let draft = try request(
          next(office, "edit", ["id": target["id"]!, "text": "移动端编辑", "kind": "text"]))
        let undone = try request(next(draft, "undo"))
        try check(
          "undo " + ext, try request(next(undone, "list", ["query": "移动端编辑"]))["total"] as? Int == 0
        )
        let changed = try request(next(undone, "redo"))
        try check(
          "redo " + ext,
          try request(next(changed, "list", ["query": "移动端编辑"]))["total"] as? Int == 1)
        let name = "edited." + ext
        try save(request(next(changed, "save")), name)
        try save(request(next(changed, "office_pdf")), "edited-" + ext + ".pdf")
        let again = try open(name)
        try check(
          stage,
          (again["items"] as! [Payload]).contains {
            ($0["text"] as? String)?.contains("移动端编辑") == true
          })
      }
      for ext in ["docx", "pptx", "xlsx"] {
        stage = "reflow " + ext
        let source = file("to_" + ext + "." + ext)
        let converted = try request(["op": "open", "path": source.path, "convert": true])
        try save(request(next(converted, "save")), "from-" + ext + ".pdf")
        try check(stage, (converted["pages"] as? Int ?? 0) > 0)
      }
      for name in [
        "sample.caj", "sample.hn", "to_txt.txt", "to_epub.epub", "chart.png", "chart.jpg",
      ] {
        stage = "convert " + name
        let imported = try open(name)
        let fileType = (name as NSString).pathExtension
        try save(request(next(imported, "save")), "from-" + fileType + ".pdf")
        try save(request(next(imported, "png")), "from-" + fileType + ".png")
        try check(stage, (imported["pages"] as? Int ?? 0) > 0)
      }
      for name in ["bad.hn", "bad.caj"] {
        try check("reject " + name, (try? open(name)) == nil)
      }
      stage = "Word alignment and lists"
      let word = try open("to_docx.docx")
      let center = try request(
        next(
          word, "edit",
          ["id": 0, "text": "", "kind": "paragraph_align", "style": ["alignment": "center"]]))
      let bullet = try request(
        next(
          center, "edit",
          ["id": 0, "text": "", "kind": "paragraph_list", "style": ["list": "bullet"]]))
      try save(request(next(bullet, "save")), "formatted.docx")
      try check(stage, (try open("formatted.docx")["total"] as? Int ?? 0) > 0)
      stage = "Spreadsheet formatting"
      let workbook = try open("to_xlsx.xlsx")
      let cells = workbook["items"] as! [Payload]
      let label = cells[0]["label"] as! String
      let filtered = try request(
        next(workbook, "list", ["part": cells[0]["part"]!, "query": "@" + label + ":" + label]))
      try check("cell range", filtered["total"] as? Int == 1)
      let styled = try request(
        next(
          workbook, "edit",
          [
            "id": 0, "kind": "number", "text": "42",
            "style": ["fill": "#FFF2CC", "numberFormat": "decimal"],
          ]))
      try save(request(next(styled, "save")), "formatted.xlsx")
      try check(
        stage, (try open("formatted.xlsx")["items"] as! [Payload])[0]["text"] as? String == "42")
      stage = "Mac host"
      let code = try String(contentsOf: file("desktop"), encoding: .utf8)
      let remote = try request(["op": "join", "code": code])
      let updated = try request(next(remote, "note", ["text": "Guest on iPhone"]))
      try save(request(next(updated, "save")), "mac-host.pdf")
      try check(stage, updated["revision"] as? Int == 1)
      _ = try request(next(updated, "leave"))
      stage = "iOS host"
      let local = try open("sample.pdf")
      let room = try request(next(local, "host", ["ip": "127.0.0.1"]))
      try (room["code"] as! String).write(to: file("mobile"), atomically: true, encoding: .utf8)
      for _ in 0..<300 {
        if FileManager.default.fileExists(atPath: file("confirmed").path) { break }
        Thread.sleep(forTimeInterval: 0.1)
      }
      let current = try request(next(local, "info"))
      try check(stage, current["revision"] as? Int == 1)
      try save(request(next(current, "save")), "mobile-host.pdf")
      _ = try request(next(current, "leave"))
      try JSONSerialization.data(withJSONObject: checks).write(
        to: file("passed.json"), options: .atomic)
    } catch {
      try? (stage + " " + error.localizedDescription).write(
        to: file("failed"), atomically: true, encoding: .utf8)
    }
  }
#endif
