import XCTest

final class Tools: XCTestCase {
  let app = XCUIApplication(bundleIdentifier: "org.bpdf.mobile.engine-lab")

  func testEnglishHomeAndReader() {
    continueAfterFailure=false
    app.launchArguments += ["-interfaceEnglish","YES","-tourFinished","YES"]
    app.launchEnvironment["BPDF_UI_FIXTURE"]="1"
    app.launch()
    let card=app.buttons["tool-compress"]
    XCTAssertTrue(card.waitForExistence(timeout:8))
    XCTAssertTrue(card.label.contains("Compress"),card.label)
    card.tap()
    XCTAssertTrue(app.buttons["print-document"].waitForExistence(timeout:8))
  }

  func testGuideThemesAndLookup() {
    continueAfterFailure = false
    app.launchArguments += ["-tourFinished", "NO"]
    app.launch()
    let next = app.buttons["下一步"]
    XCTAssertTrue(next.waitForExistence(timeout: 8))
    next.tap()
    XCTAssertTrue(app.staticTexts["2 / 3"].waitForExistence(timeout: 3))
    next.tap()
    app.buttons["开始使用"].tap()
    let theme = app.buttons["主题"]
    XCTAssertTrue(theme.waitForExistence(timeout: 4))
    theme.tap()
    let fuji = app.buttons["富士晨曦"]
    XCTAssertTrue(fuji.waitForExistence(timeout: 4))
    if !fuji.isHittable { app.swipeUp() }
    fuji.tap()
    XCTAssertTrue(fuji.isSelected)
    let system = app.buttons.matching(NSPredicate(format:"label CONTAINS %@", "跟随系统")).firstMatch
    if !system.isHittable { app.swipeDown() }
    system.tap()
    app.buttons["完成"].tap()
    let search = app.textFields["tool-search"]
    search.tap()
    search.typeText("shrink")
    XCTAssertTrue(app.buttons["tool-compress"].waitForExistence(timeout: 3))
    XCTAssertFalse(app.buttons["tool-merge"].exists)
  }

  func testPageTextEditing() {
    continueAfterFailure = false
    app.launchEnvironment["BPDF_UI_FIXTURE"] = "1"
    app.launch()
    let merge = app.buttons["tool-merge"]
    XCTAssertTrue(merge.waitForExistence(timeout: 8))
    merge.tap()
    let page = app.descendants(matching: .any)["page-canvas"]
    XCTAssertTrue(page.waitForExistence(timeout: 8))
    app.buttons["edit-mode"].tap()
    let bounds = page.frame
    let scale = min((bounds.width-20)/595, (bounds.height-20)/842)
    let x = (bounds.width-595*scale)/2 + 102*scale
    let y = (bounds.height-842*scale)/2 + 103*scale
    page.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx:x,dy:y)).tap()
    let input = app.descendants(matching: .any)["quick-input"]
    XCTAssertTrue(input.waitForExistence(timeout: 5))
    XCTAssertTrue((input.value as? String ?? "").contains("Original editable"))
    input.typeText(" QA")
    app.buttons["quick-apply"].tap()
    XCTAssertTrue(input.waitForNonExistence(timeout: 5))
    XCTAssertTrue(app.buttons["撤销"].isEnabled)
    app.buttons["撤销"].tap()
  }

  func testPendingPDFInputSurvivesRelaunch() {
    continueAfterFailure = false
    app.launchEnvironment["BPDF_UI_FIXTURE"] = "1"
    let input = app.descendants(matching: .any)["quick-input"]
    for pass in 0..<2 {
      app.launch()
      let merge=app.buttons["tool-merge"]
      XCTAssertTrue(merge.waitForExistence(timeout:8))
      merge.tap()
      let page=app.descendants(matching:.any)["page-canvas"]
      XCTAssertTrue(page.waitForExistence(timeout:8))
      app.buttons["edit-mode"].tap()
      let bounds=page.frame
      let scale=min((bounds.width-20)/595,(bounds.height-20)/842)
      page.coordinate(withNormalizedOffset:.zero).withOffset(CGVector(
        dx:(bounds.width-595*scale)/2+102*scale,dy:(bounds.height-842*scale)/2+103*scale)).tap()
      XCTAssertTrue(input.waitForExistence(timeout:6))
      if pass==0 {
        input.tap()
        input.typeText(" SavedInput")
        XCTAssertTrue(app.staticTexts["草稿已保存到本机"].waitForExistence(timeout:5))
        app.terminate()
      } else {
        let restore=app.buttons["恢复到输入框"]
        XCTAssertTrue(restore.waitForExistence(timeout:5))
        restore.tap()
        XCTAssertTrue((input.value as? String ?? "").contains("SavedInput"))
        app.buttons["quick-apply"].tap()
        XCTAssertTrue(input.waitForNonExistence(timeout:6))
      }
    }
  }
  func testScannerProcessesTwoPhotos() {
    continueAfterFailure=false
    app.launchEnvironment["BPDF_SCAN_FIXTURE"]="1"
    app.launch()
    let scan=app.buttons["scanner"]
    XCTAssertTrue(scan.waitForExistence(timeout:8))
    scan.tap()
    let filters=app.segmentedControls.firstMatch.buttons
    XCTAssertTrue(filters["增强"].waitForExistence(timeout:8))
    XCTAssertEqual(filters.count,5)
    filters["黑白"].tap()
    app.buttons["裁边"].tap()
    let crop=app.buttons["应用裁剪"]
    XCTAssertTrue(crop.waitForExistence(timeout:5))
    crop.tap()
    app.buttons["下一页"].firstMatch.tap()
    filters["票据"].tap()
    app.buttons["生成 PDF"].tap()
    XCTAssertTrue(app.descendants(matching:.any)["page-canvas"].waitForExistence(timeout:12))
    XCTAssertTrue(app.buttons["2 / 2"].exists || app.buttons["1 / 2"].exists)
  }

  func testBatchPageExport() {
    continueAfterFailure=false
    app.launchEnvironment["BPDF_UI_FIXTURE"]="1"
    app.launch()
    let merge=app.buttons["tool-merge"]
    XCTAssertTrue(merge.waitForExistence(timeout:8))
    merge.tap()
    let choose=app.buttons["batch-pages"]
    XCTAssertTrue(choose.waitForExistence(timeout:6))
    choose.tap()
    let all=app.buttons["全选"]
    XCTAssertTrue(all.waitForExistence(timeout:5))
    all.tap()
    let process=app.buttons.matching(NSPredicate(format:"label BEGINSWITH %@", "处理 ")).firstMatch
    XCTAssertTrue(process.waitForExistence(timeout:6))
    process.tap()
    app.buttons["提取为 PDF"].tap()
    XCTAssertTrue(app.staticTexts["result-ready"].waitForExistence(timeout:10))
    app.buttons["result-done"].tap()
  }

  func testInlineEditing() {
    continueAfterFailure = false
    app.launchEnvironment["BPDF_UI_FIXTURE"] = "1"
    app.launch()
    let create = app.buttons["new-document"]
    XCTAssertTrue(create.waitForExistence(timeout: 8))
    create.tap()
    app.buttons["新建 Word 文档"].tap()
    let input = app.descendants(matching: .any)["quick-input"]
    XCTAssertTrue(input.waitForExistence(timeout: 6))
    input.tap()
    input.typeText("InlineDraft")
    app.buttons["quick-apply"].tap()
    XCTAssertTrue(input.waitForNonExistence(timeout: 6))
    XCTAssertTrue(app.buttons.matching(NSPredicate(format:"label CONTAINS %@", "InlineDraft")).firstMatch.waitForExistence(timeout: 4))
  }

  func testRecentFiles() {
    app.launchEnvironment["BPDF_UI_HISTORY"]=UUID().uuidString
    continueAfterFailure = false
    app.launchEnvironment["BPDF_UI_FIXTURE"] = "1"
    app.launch()
    let recent = app.buttons.matching(identifier: "recent-open")
    let home = app.buttons["home"]
    let merge = app.buttons["tool-merge"]
    XCTAssertTrue(merge.waitForExistence(timeout: 8))
    merge.tap()
    XCTAssertTrue(home.waitForExistence(timeout: 10))
    home.tap()
    XCTAssertTrue(recent.firstMatch.waitForExistence(timeout: 5))
    app.terminate()
    app.launch()
    XCTAssertTrue(recent.firstMatch.waitForExistence(timeout: 8))
    recent.firstMatch.tap()
    XCTAssertTrue(home.waitForExistence(timeout: 10))
    home.tap()
    XCTAssertTrue(recent.firstMatch.waitForExistence(timeout: 5))
    XCTAssertEqual(recent.count, 1)
    app.buttons["recent-remove"].tap()
    XCTAssertTrue(recent.firstMatch.waitForNonExistence(timeout: 4))
    merge.tap()
    XCTAssertTrue(home.waitForExistence(timeout: 10))
    home.tap()
    app.buttons["清空记录"].tap()
    app.alerts.buttons["清空"].tap()
    XCTAssertTrue(recent.firstMatch.waitForNonExistence(timeout: 4))
  }

  func testLocalProfile() {
    app.launchEnvironment["BPDF_UI_HISTORY"]=UUID().uuidString
    continueAfterFailure = false
    app.launchEnvironment["BPDF_UI_FIXTURE"] = "1"
    app.launch()
    let profile = app.buttons["profile"]
    let home = app.buttons["home"]
    let merge = app.buttons["tool-merge"]
    let recent = app.buttons["recent-open"]
    XCTAssertTrue(merge.waitForExistence(timeout: 8))
    merge.tap()
    XCTAssertTrue(home.waitForExistence(timeout: 10))
    let export=app.buttons["export-document"]
    XCTAssertTrue(export.waitForExistence(timeout:5),app.debugDescription)
    export.tap()
    XCTAssertTrue(app.buttons["result-done"].waitForExistence(timeout: 8))
    app.buttons["result-done"].tap()
    home.tap()
    XCTAssertTrue(profile.waitForExistence(timeout: 5))
    profile.tap()
    app.buttons["处理记录与保存路径"].tap()
    XCTAssertTrue(app.staticTexts["已生成 · 未确认保存位置"].firstMatch.waitForExistence(timeout: 5))
    app.buttons["清空全部"].tap()
    app.alerts.buttons["清空"].tap()
    XCTAssertTrue(app.staticTexts["暂无处理记录"].waitForExistence(timeout: 5))
    app.navigationBars.buttons.element(boundBy: 0).tap()
    app.buttons["设置"].tap()
    let toggle = app.switches["record-history"].firstMatch
    XCTAssertTrue(toggle.waitForExistence(timeout: 4))
    if toggle.value as? String == "1" {
      toggle.coordinate(withNormalizedOffset: CGVector(dx: 0.94, dy: 0.5)).tap()
    }
    XCTAssertEqual(toggle.value as? String, "0")
    app.navigationBars.buttons.element(boundBy: 0).tap()
    app.buttons["完成"].tap()
    merge.tap()
    XCTAssertTrue(home.waitForExistence(timeout: 10))
    home.tap()
    XCTAssertTrue(profile.waitForExistence(timeout: 5))
    XCTAssertFalse(recent.exists)
    profile.tap()
    app.buttons["设置"].tap()
    XCTAssertTrue(toggle.waitForExistence(timeout: 4))
    if toggle.value as? String == "0" {
      toggle.coordinate(withNormalizedOffset: CGVector(dx: 0.94, dy: 0.5)).tap()
    }
    XCTAssertEqual(toggle.value as? String, "1")
  }

  func testFilePicker() {
    continueAfterFailure = false
    app.launchArguments.append("--ui-check")
    app.launch()
    let compress = app.buttons["tool-compress"]
    XCTAssertTrue(compress.waitForExistence(timeout: 8))
    XCTAssertFalse(app.navigationBars.firstMatch.exists)
    compress.tap()
    XCTAssertTrue(app.navigationBars.firstMatch.waitForExistence(timeout: 8))
  }

  func testEveryCard() {
    continueAfterFailure = false
    app.launchEnvironment["BPDF_UI_FIXTURE"] = "1"
    app.launch()
    let tools = [
      "compress", "merge", "to_docx", "split", "rotate", "extract", "delete", "reorder", "resize",
      "crop", "blank_page", "page_numbers", "clear_reviews",
      "to_pptx", "to_xlsx", "png", "pdfa", "to_txt", "to_md", "to_epub", "word_pdf", "ppt_pdf",
      "excel_pdf", "images_pdf", "epub_pdf",
      "caj_pdf", "file_pdf", "file_images", "repair", "ocr", "gray", "watermark",
      "remove_watermark", "protect",
      "unlock", "raster", "flatten", "fields", "note", "text",
    ]
    for id in tools {
      XCTContext.runActivity(named: "Select " + id) { _ in
        let card = app.buttons["tool-" + id]
        let box = app.textFields["tool-search"]
        XCTAssertTrue(box.exists || box.waitForExistence(timeout: 6))
        if !card.exists || !card.isHittable {
          // All groups are now visible on one scrollable shelf.
          for _ in 0..<9 {
            if card.exists && card.isHittable { break }
            app.swipeUp(velocity: .slow)
          }
        }
        XCTAssertTrue(card.isHittable, id)
        card.tap()
        let apply = app.buttons["apply-" + id]
        XCTAssertTrue(apply.exists || apply.waitForExistence(timeout: 6), id)
        XCTAssertTrue(
          app.descendants(matching: .any)["page-canvas"].waitForExistence(timeout: 8), id)
        if !["merge", "protect", "unlock", "fields", "note", "text", "watermark"].contains(id) {
          if id == "compress" {
            XCTAssertTrue(app.staticTexts["source-size"].exists)
            let choices = app.segmentedControls.firstMatch.buttons
            XCTAssertEqual(choices.count, 5)
            for name in ["无损", "大", "中", "小", "极小"] { XCTAssertTrue(choices[name].exists) }
            choices["小"].tap()
          }
          XCTAssertTrue(apply.isHittable && apply.isEnabled, id)
          apply.tap()
          if ["rotate", "resize", "crop", "reorder", "remove_watermark"].contains(id) {
            let confirm = app.buttons["confirm-export"]
            XCTAssertTrue(confirm.waitForExistence(timeout: 6), id)
            confirm.tap()
          }
          XCTAssertTrue(app.staticTexts["result-ready"].waitForExistence(timeout: 12), id)
          XCTAssertTrue(app.buttons["save-file"].exists)
          if id == "compress" {
            XCTAssertTrue(app.descendants(matching: .any)["size-comparison"].exists)
          }
          app.buttons["result-done"].tap()
          print("BPDF_OUTPUT_OK " + id)
        }
        let home = app.buttons["home"]
        XCTAssertTrue(home.exists || home.waitForExistence(timeout: 4))
        home.tap()
        print("BPDF_CARD_OK " + id)
      }
    }
    let search = app.textFields["tool-search"]
    XCTAssertTrue(search.waitForExistence(timeout: 6))
    search.tap()
    search.typeText("xlsx")
    XCTAssertTrue(app.buttons["tool-to_xlsx"].waitForExistence(timeout: 3))
    XCTAssertFalse(app.buttons["tool-compress"].exists)
    app.buttons["tool-to_xlsx"].tap()
    XCTAssertTrue(app.buttons["reader-tools"].waitForExistence(timeout: 6))
    app.buttons["reader-tools"].tap()
    let toolSearch = app.textFields["tool-search"]
    XCTAssertTrue(toolSearch.waitForExistence(timeout: 4))
    toolSearch.tap()
    toolSearch.typeText("compress")
    XCTAssertTrue(app.buttons["tool-compress"].waitForExistence(timeout: 4))
    app.buttons["tool-compress"].tap()
    XCTAssertTrue(app.buttons["apply-compress"].waitForExistence(timeout: 4))
  }
}
