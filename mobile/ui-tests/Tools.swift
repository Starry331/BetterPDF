import XCTest

final class Tools: XCTestCase {
  let app = XCUIApplication(bundleIdentifier: "org.bpdf.mobile.engine-lab")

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
          let categories: [(String, [String])] = [
            (
              "square.stack.3d.up",
              ["split", "rotate", "extract", "delete", "reorder", "resize", "crop", "blank_page", "page_numbers"]
            ),
            ("arrow.up.doc", ["to_pptx", "png", "pdfa", "to_txt", "to_md", "to_epub"]),
            (
              "arrow.down.doc",
              [
                "word_pdf", "ppt_pdf", "excel_pdf", "images_pdf", "epub_pdf", "caj_pdf", "file_pdf",
                "file_images",
              ]
            ),
            ("wand.and.stars", ["repair", "ocr", "gray"]),
            (
              "lock.shield",
              ["watermark", "remove_watermark", "protect", "unlock", "raster", "flatten", "clear_reviews"]
            ),
            ("pencil.and.outline", ["fields", "note", "text"]),
          ]
          let name = try! XCTUnwrap(categories.first { $0.1.contains(id) }?.0)
          let category = app.buttons["group-" + name]
          if !category.isHittable { app.swipeUp() }
          category.tap()
          XCTAssertTrue(card.waitForExistence(timeout: 3))
          if !card.isHittable { app.swipeUp() }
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
    XCTAssertTrue(app.buttons["tool-compress"].waitForExistence(timeout: 4))
    app.buttons["tool-compress"].tap()
    XCTAssertTrue(app.buttons["apply-compress"].waitForExistence(timeout: 4))
  }
}
