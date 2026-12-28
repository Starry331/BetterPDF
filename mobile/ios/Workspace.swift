import SwiftUI
import UniformTypeIdentifiers

@main
struct MobileLab: App {
  init() {
    setenv("TESSDATA_PREFIX", Bundle.main.bundleURL.appendingPathComponent("tessdata").path, 1)
  }
  @AppStorage("interfaceEnglish") var english=false
  var body: some Scene {
    WindowGroup { ThemedReader().environment(\.locale,Locale(identifier:english ? "en" : "zh-Hans")).id(english) }
  }
}

struct Share: UIViewControllerRepresentable {
  let url: URL
  func makeUIViewController(context: Context) -> UIActivityViewController {
    UIActivityViewController(activityItems: [url], applicationActivities: nil)
  }
  func updateUIViewController(_ c: UIActivityViewController, context: Context) {}
}

struct Reader: View {
  @State private var recoveries: [Payload] = []
  @State private var recoveryKey = ""
  @State private var removing = ""
  @Environment(\.scenePhase) var scene
  @State private var syncFailures = 0
  @State private var polling = false
  @State private var rapidUntil = Date.distantPast
  @State private var doc: Payload = [:]
  @State private var page = 0
  @State private var picture: UIImage?
  @State private var picking = false
  @State private var share: URL?
  @State private var sizeBefore: Int64?
  @State private var sizeAfter: Int64?
  @State private var sharing = false
  @State private var outputID: UUID?
  @State private var panel = ""
  @State private var error = ""
  @State private var cacheLabel = ""
  @State private var showingCache = false
  @State private var value = ""
  @State private var password = ""
  @State private var code = ""
  @State private var ip = ""
  @State private var item: Payload = [:]
  @State private var busy = ""
  @State private var merging = false
  @State private var fields: [Payload] = []
  @State private var fieldValue = ""
  @State private var pending: URL?
  @State private var pendingRecent: RecentFile?
  @State private var scanning=false
  @State private var typingSource = ""
  @State private var quick = ""
  @State private var editMode = false
  @State private var editHint = ui("点按页面中的文字或图片")
  @State private var auxiliary: Tool?
  @State private var auxiliaryURL: URL?
  @State private var warnings = ""
  @State private var dirty = false
  @State private var replacing = false
  @State private var offset = 0
  @State private var query = ""
  @State private var part = ""
  @State private var address = ""
  @State private var editingKind = "text"
  @State private var styles: [String: Int] = [:]
  @State private var pointSize = 0
  @State private var objects: [Payload] = []
  @State private var replacement = ""
  @State private var format = ""
  @State private var fill = ""
  @State private var color = ""
  @State private var paragraphDelete = false
  @State private var originalDraft = ""
  @State private var rows: [Payload] = []
  @State private var search = ""
  @State private var fuzzy = false
  @State private var roomDraft: String?
  @State private var lastMatch: (query: String, fuzzy: Bool, page: Int, line: String)?
  @State private var extracted = ""
  @State private var title = ""
  @Environment(\.accessibilityReduceMotion) private var reduceMotion
  var pages: Int { doc["pages"] as? Int ?? 0 }
  var guest: Bool { doc["guest"] as? Bool == true }
  var hosting: Bool { doc["hosting"] as? Bool == true }
  @State private var choosing = false
  @State private var selected: Tool?
  @State private var queued: Tool?
  @State private var target = ""
  @State private var review:[Payload] = []
  @State private var comparison: [String] = []
  @State private var batch = false
  @State private var pendingBatch: Payload?
  @State private var level = "balanced"
  @State private var language = "auto"
  @State private var closing = false
  @State private var order: [Int] = []
  @State private var marks: [Int] = []
  @State private var watermark = ""
  @State private var opacity = 0.25
  @State private var angle = 90
  @State private var inset = 18
  @State private var sheetSize = "A4"
  @State private var jump = ""
  var allowedFiles: [UTType] {
    if merging { return [.pdf] }
    let formats =
      (auxiliary ?? queued)?.formats ?? [
        "pdf", "docx", "xlsx", "pptx", "txt", "png", "jpg", "jpeg", "epub", "caj", "hn", "nh",
      ]
    let types = formats.compactMap { UTType(filenameExtension: $0) }
    return types.isEmpty ? [.data] : types
  }
  func choose(_ tool: Tool) {
    level = "balanced"
    target = ""
    if doc.isEmpty {
      queued = tool
      merging = false
      #if targetEnvironment(simulator) && DEBUG
        if ProcessInfo.processInfo.environment["BPDF_UI_FIXTURE"] == "1" {
          let ext = tool.formats[0]
          let fixture: String
          switch tool.id {
          case "compress": fixture = "scan.pdf"
          case "remove_watermark": fixture = "watermark.pdf"
          case "clear_reviews": fixture = "note.pdf"
          case "ocr", "to_docx", "to_xlsx", "to_pptx", "to_md", "to_txt", "to_epub":
            fixture = "scanned.pdf"
          default: fixture = "sample." + ext
          }
          open(FileManager.default.temporaryDirectory.appendingPathComponent("bpdf-ui-" + fixture))
          return
        }
      #endif
      picking = true
    } else if tool.group == .input {
      auxiliary = tool
      merging = false
      choosing = false
    } else {
      withAnimation(reduceMotion ? nil : .easeOut(duration: 0.14)) { selected = tool }
      choosing = false
    }
  }
  func convert(_ tool: Tool, _ file: URL) {
    auxiliaryURL = file
    let args: Payload = ["op":"convert_input", "kind":tool.id, "path":file.path, "password":password]
    password = ""
    call(next(doc,"convert_input",args), access:file) { result in
      var data = result
      data["sourceName"] = file.lastPathComponent
      data["operation"] = tool.title
      auxiliary = nil
      auxiliaryURL = nil
      publish(data)
    }
  }
  func apply(_ tool: Tool) {
    switch tool.id {
    case "merge":
      merging = true
      picking = true
    case "protect": panel = "加密副本"
    case "rotate": panel = "旋转页面"
    case "resize": panel = "纸张尺寸"
    case "crop": panel = "裁剪页面"
    case "watermark": panel = "添加水印"
    case "reorder":
      order = Array(1...pages)
      panel = "整理页面"
    case "remove_watermark":
      run("marks") { data in
        marks = data["pages"] as? [Int] ?? []
        panel = "移除水印"
      }
    case "fields":
      run("fields") { r in
        fields = r["fields"] as? [Payload] ?? []
        panel = "本页表单"
      }
    case "text":
      run("text") {
        extracted = $0["text"] as? String ?? ""
        panel = "本页文字"
      }
    case "note":
      selected = nil
      value = ""
      quick = "note"
    case "word_pdf", "ppt_pdf", "excel_pdf", "images_pdf", "epub_pdf", "caj_pdf", "file_pdf":
      run("save", ["label": tool.title], publish)
    case "png", "file_images": run("png", ["label": tool.title], publish)
    default:
      run(
        "export", ["kind": tool.id == "compress" ? level : tool.id, "targetBytes": tool.id == "compress" ? Int((Double(target) ?? 0)*1e6) : 0, "language": language, "label": tool.title], publish)
    }
  }
  func close() {
    run("close") { _ in
      roomDraft = nil
      doc = [:]
      rows = []
      fields = []
      item = [:]
      code = ""
      selected = nil
      picture = nil
      extracted = ""
      value = ""
      fieldValue = ""
      watermark = ""
      pending = nil
      password = ""
      share = nil
      dirty = false
    }
  }

  func call(_ args: Payload, access: URL? = nil, recent: RecentFile? = nil, then: @escaping (Payload) -> Void) {
    guard busy.isEmpty else { return }
    var cmd = args
    let id = UUID().uuidString
    cmd["requestId"] = id
    busy = id
    let input = cmd
    DispatchQueue.global(qos: .userInitiated).async {
      var resolved = access
      let result = Result { () -> Payload in
        var requestBody = input
        let label = requestBody.removeValue(forKey: "label") as? String
        if let recent {
          let file = try recent.resolve()
          resolved = file
          requestBody["path"] = file.path
        }
        let scoped = resolved?.startAccessingSecurityScopedResource() ?? false
        defer { if scoped { resolved?.stopAccessingSecurityScopedResource() } }
        if recent != nil, let file = resolved, !FileManager.default.isReadableFile(atPath: file.path) {
          throw Problem(ui("文件已移动或访问权限已过期，请重新选择文件。"))
        }
        var data = try request(requestBody)
        if input["op"] as? String == "open", RecentFiles.enabled, let file = resolved {
          let entry = RecentFile(url: file)
          Task { try? await RecentFiles.shared.remember(entry, replacing: recent?.id) }
        }
        if let op = input["op"] as? String, ["save","export","merge","png","office_pdf"].contains(op) {
          let kind = input["kind"] as? String ?? op
          data["operation"] = label ?? ProcessedFile.label(for: kind)
        }
        return data
      }
      let openedURL = resolved
      DispatchQueue.main.async {
        guard busy == id else { return }
        busy = ""
        if input["op"] as? String == "convert_input", case .failure(let problem) = result,
           problem.localizedDescription != "PASSWORD_REQUIRED" {
          auxiliary = nil
          auxiliaryURL = nil
        }
        if recent != nil { pending = openedURL }
        switch result {
        case .success(let data):
          if ["open","create","recover","join"].contains(input["op"] as? String ?? "") {
            typingSource = (input["password"] as? String ?? "").isEmpty
              ? (openedURL?.standardizedFileURL.path ?? data["documentId"] as? String ?? "") : ""
          }
          then(data)
        case .failure(let problem):
          if problem.localizedDescription == "PASSWORD_REQUIRED" {
            panel = "打开密码"
          } else if problem.localizedDescription != "CANCELLED" {
            error = problem.localizedDescription.contains("FUZZY_QUERY_TOO_LONG")
              ? ui("模糊查找最多支持 63 个字符") : problem.localizedDescription
          }
        }
      }
    }
  }
  func run(_ op: String, _ fields: Payload = [:], _ done: @escaping (Payload) -> Void) {
    var args = fields
    if pages == 0 && ["edit","undo","redo"].contains(op) {
      args["offset"] = offset
      args["query"] = query
      args["part"] = part
    }
    args["page"] = page
    call(next(doc, op, args), then: done)
  }
  func display(_ current: Payload) {
    roomDraft = nil
    doc = current
    if pages > 0 {
      page = min(page, pages - 1)
      run("render") { result in
        if let path = result["path"] as? String { picture = UIImage(contentsOfFile: path) }
      }
    } else {
      rows = current["items"] as? [Payload] ?? []
      offset = 0
    }
  }
  // Keep the current page on screen during a LAN interruption. No timer
  // outside the active room and no refresh while the user is filling a form.
  func syncIfIdle() {
    guard scene == .active, guest || hosting, !polling, busy.isEmpty, panel.isEmpty, quick.isEmpty,
      !closing, !batch, !sharing, !choosing, !picking, error.isEmpty,
      let id = doc["documentId"] as? String else { return }
    polling = true
    let input = next(doc, guest ? "sync" : "info")
    DispatchQueue.global(qos: .utility).async {
      let result = Result { try request(input) }
      DispatchQueue.main.async {
        polling = false
        guard doc["documentId"] as? String == id, guest || hosting else { return }
        switch result {
        case .failure(let issue):
          if issue.localizedDescription == "Busy" { return }
          if issue.localizedDescription.contains("COLLAB_CONFLICT") {
            error = ui("请在协作面板查看待确认修改，核对最新文档后再提交。")
            syncFailures = 0
            return
          }
          syncFailures = min(5, syncFailures + 1)
        case .success(let data):
          syncFailures = 0
          guard busy.isEmpty, panel.isEmpty,
            (data["revision"] as? Int ?? 0) > (doc["revision"] as? Int ?? 0) else { return }
          rapidUntil = Date().addingTimeInterval(3)
          dirty = true
          display(data)
        }
      }
    }
  }
  func listRecoveries() {
    queued = nil
    pending = nil
    pendingRecent = nil
    call(["op":"recoveries"]) { result in
      recoveries = result["entries"] as? [Payload] ?? []
      panel = "恢复自动保存"
    }
  }
  func recover(_ key: String) {
    recoveryKey = key
    call(["op":"recover","key":key,"password":password]) { data in
      adopt(data)
      dirty = true
      title = ui("已恢复.") + (data["format"] as? String ?? "pdf")
      password = ""
      recoveryKey = ""
    }
  }
  func adopt(_ data: Payload) {
    quick = ""
    editMode = false
    auxiliary = nil
    auxiliaryURL = nil
    page = 0
    picture = nil
    code = ""
    value = ""
    query = ""
    part = ""
    search = ""
    lastMatch = nil
    roomDraft = nil
    title = pending?.lastPathComponent ?? "BPDF"
    pendingRecent = nil
    pending = nil
    panel = ""
    dirty = false
    selected = queued
    queued = nil
    display(data)
  }
  func reopen(_ file: RecentFile) {
    queued = nil
    merging = false
    pending = nil
    password = ""
    pendingRecent = file
    call(["op": "open", "convert": false], recent: file, then: adopt)
  }
  func open(_ url: URL) {
    pendingRecent = nil
    pending = url
    let args: Payload = [
      "op": "open", "path": url.path, "password": password,
      "convert": queued?.group == .input,
    ]
    password = ""
    call(args, access: url, then: adopt)
  }
  func turn(_ delta: Int) {
    guard busy.isEmpty, (0..<pages).contains(page + delta) else { return }
    let target = page + delta
    call(next(doc, "render", ["page": target])) { result in
      guard let path = result["path"] as? String, let nextImage = UIImage(contentsOfFile: path)
      else {
        error = ui("无法读取此页")
        return
      }
      page = target
      picture = nextImage
    }
  }
  func list(_ n: Int, advance: Bool = false) {
    run("list", ["offset": n, "query": query, "part": part]) { result in
      doc["total"] = result["total"]
      if n > 0 && (result["total"] as? Int ?? 0) <= n {
        list(0)
        return
      }
      rows = result["items"] as? [Payload] ?? []
      offset = n
      if advance, let row=rows.first(where: { $0["editable"] as? Bool == true }) { editItem(row) }
    }
  }
  var isSheet: Bool { doc["format"] as? String == "xlsx" }
  var isWord: Bool { doc["format"] as? String == "docx" }
  var parts: [String] { doc["parts"] as? [String] ?? [] }
  var labels: [String: String] { doc["labels"] as? [String: String] ?? [:] }
  var scope: String { part.isEmpty && parts.count == 1 ? parts[0] : part }
  func groupSize(_ i: Int) -> Int {
    guard isWord,query.isEmpty,rows.indices.contains(i) else {return 1}
    let size = min(rows.count-i, rows[i]["flow"] as? Int ?? 1)
    let lines = rows[i..<(i+size)].compactMap { $0["text"] as? String }
    guard lines.count == size, lines.allSatisfy({ $0.rangeOfCharacter(from: .newlines) == nil && !$0.contains("\t") }),
          lines.joined(separator:"\n").utf8.count<32768 else { return 1 }
    return size
  }
  func editTogether(_ i:Int) {
    let count=groupSize(i)
    guard count>1 else {return}
    editItem(rows[i])
    editingKind="paragraph_flow"
    item["count"]=count
    value=rows[i..<(i+count)].compactMap { $0["text"] as? String }.joined(separator:"\n")
  }
  func editItem(_ row: Payload) {
    item = row
    value = row["text"] as? String ?? ""
    let kind = row["kind"] as? String ?? "text"
    editingKind = ["formula", "number"].contains(kind) ? kind : "text"
    address = row["label"] as? String ?? ""
    styles = [:]
    pointSize = 0
    format = ""
    fill = ""
    color = ""
    replacement = ""
    originalDraft = ""
    if isSheet && address.isEmpty { panel = "编辑内容" }
    else { quick = "office" }
  }
  func updated(_ data: Payload) {
    dirty = true
    panel = ""
    if data["format"] as? String == "pdf" {
      display(data)
      return
    }
    doc = data
    if offset > 0 && offset >= (data["total"] as? Int ?? 0) {
      list(0)
    } else {
      rows = data["items"] as? [Payload] ?? []
    }
  }
  func pickObject(_ x: CGFloat, _ y: CGFloat) {
    run("pick_object",["x":Double(x),"y":Double(y)]) { result in
      guard let row = result["item"] as? Payload else {
        editHint = ui("未选中，请点按文字或使用对象列表")
        return
      }
      if row["kind"] as? String == "text" {
        item = row
        value = row["text"] as? String ?? ""
        quick = "editObject"
      } else {
        objects = [row]
        panel = "编辑文字与图片"
      }
    }
  }

  var editStrip: some View {
    VStack(spacing:2) {
      if !guest && !hosting { Text(editHint).font(.caption).foregroundStyle(.secondary) }
      HStack(spacing: 16) {
        if !guest && !hosting {
          Button(ui("对象列表"),systemImage:"list.bullet") {
            run("objects") { result in
              objects = result["items"] as? [Payload] ?? []
              panel = "编辑文字与图片"
            }
          }.labelStyle(.iconOnly)
        }
        Button(ui("批注")) { value = ""; quick = "note" }
        if !guest { Button(ui("高亮")) { value = search; quick = "highlight" } }
        if !guest && !hosting {
          Button(ui("撤销"),systemImage:"arrow.uturn.backward") { run("undo",[:],updated) }
            .disabled(doc["canUndo"] as? Bool != true).labelStyle(.iconOnly)
          Button(ui("重做"),systemImage:"arrow.uturn.forward") { run("redo",[:],updated) }
            .disabled(doc["canRedo"] as? Bool != true).labelStyle(.iconOnly)
        }
      }.frame(minHeight:44)
    }.frame(maxWidth:.infinity).background(.bar)
  }

  var quickEditor: some View {
    let office = quick == "office"
    let pdfText = quick == "editObject"
    let highlight = quick == "highlight"
    let flow=office && editingKind=="paragraph_flow"
    let count=flow ? item["count"] as? Int ?? 1 : 1
    let hint = flow ? ui("连续编辑，每段一行") : pdfText ? ui("单行文字") : office ? (isSheet ? address : ui("编辑内容")) : (highlight ? ui("高亮本页匹配文字") : ui("输入批注"))
    let id = (office || pdfText) ? (item["id"] as? Int ?? -1) : -1
    let location = (flow ? "flow-\(count):" : "") + "\(quick):\(page):\(id):" + (office ? (item["part"] as? String ?? scope) + ":" + address : "")
    let source = typingSource.isEmpty && title.hasPrefix("扫描") ? (doc["documentId"] as? String ?? "") : typingSource
    let args: Payload = (guest || hosting || highlight || source.isEmpty) ? [:] :
      ["source":source,"session":doc["documentId"] ?? "","location":location,"original":value,"revision":doc["revision"] ?? 0]
    let after = rows.firstIndex { $0["id"] as? Int == id }.map { $0+count } ?? rows.count
    let moreRows = office && offset+rows.count < (doc["total"] as? Int ?? 0)
    let following = office ? rows.dropFirst(after).first { $0["editable"] as? Bool == true } : nil
    return QuickInput(label:hint, initial:value, singleLine:pdfText,fields:args,canAdvance:following != nil || moreRows,
      more: ((office && !flow) || pdfText) ? { draftText in
        value = draftText
        if office && isSheet && draftText.hasPrefix("=") { editingKind = "formula" }
        if pdfText {
          var draft = item
          draft["text"] = value
          objects = [draft]
        }
        quick = ""
        panel = pdfText ? "编辑文字与图片" : "编辑内容"
      } : nil,
      cancel: { quick = ""; value = "" },
      submit: { draft,advance,applied in
        if (office || pdfText) && draft == value {
          applied()
          quick = ""
          value = ""
          if advance, let following { editItem(following) }
          else if advance && moreRows { list(offset+80,advance:true) }
          return
        }
        var fields: Payload = [highlight ? "query":"text": draft]
        if office {
          fields["id"] = item["id"]
          fields["kind"] = isSheet ? "auto" : editingKind
          if flow && draft.components(separatedBy:"\n").count != count {
            error=ui("每个段落请保留一行");return
          }
          fields["style"] = ["count":count, "address":address,"part":item["part"] as? String ?? scope]
        }
        if pdfText {
          fields["id"] = item["id"]
          fields["kind"] = "text"
        }
        run(office ? "edit":quick,fields) { data in
          quick = ""
          value = ""
          applied()
          updated(data)
          if advance, let target = following?["id"] as? Int,
             let next = rows.first(where:{ $0["id"] as? Int == target }) { editItem(next) }
          else if advance && moreRows && following == nil { list(offset+80,advance:true) }
        }
      }).id(location)
  }

  var officeView: some View {
    VStack(spacing: 0) {
      HStack {
        Image(systemName: "magnifyingglass").foregroundStyle(.secondary)
        TextField(isSheet ? ui("内容、@A1 或 @A1:C8") : ui("在文档中查找"), text: $query)
          .submitLabel(.search).onSubmit { list(0) }
        if !query.isEmpty {
          Button(ui("清空"), systemImage: "xmark.circle.fill") {
            query = ""
            list(0)
          }.labelStyle(.iconOnly)
        }
        if !isWord {
          Menu {
            Button(ui("全部")) {
              part = ""
              list(0)
            }
            ForEach(parts, id: \.self) { key in
              Button(labels[key] ?? key) {
                part = key
                list(0)
              }
            }
          } label: {
            Label(
              part.isEmpty ? (isSheet ? ui("工作表") : ui("幻灯片")) : labels[part] ?? part,
              systemImage: "chevron.down"
            ).lineLimit(1)
          }
        }
      }.padding(12).background(
        Color(uiColor: .secondarySystemBackground), in: .rect(cornerRadius: 14)
      ).padding(.horizontal)
      if isSheet && !rows.isEmpty {
        SheetView(
          items: rows, labels: labels,
          canInsert: query.isEmpty && offset == 0 && rows.count == doc["total"] as? Int,
          select: editItem
        ).id(offset)
      } else {
        ScrollViewReader { proxy in
          List {
            if rows.isEmpty {
              ContentUnavailableView(ui("暂无内容"), systemImage: "doc.text.magnifyingglass")
            }
            ForEach(rows.indices, id: \.self) { i in
              let row = rows[i]
              let label = row["label"] as? String ?? ""
              let section = labels[row["part"] as? String ?? ""] ?? ""
              Button {
                editItem(row)
              } label: {
                HStack(alignment: .firstTextBaseline, spacing: 12) {
                  if !isWord {
                    Text(part.isEmpty && parts.count > 1 ? section + " · " + label : label)
                      .font(.footnote.monospaced().weight(.medium)).foregroundStyle(
                        isSheet ? Color.green : Color.blue
                      )
                      .frame(minWidth: 40, alignment: .leading)
                  }
                  Text(
                    (row["text"] as? String ?? "").isEmpty
                      ? ui("点按输入正文") : (row["text"] as? String ?? "")
                  ).foregroundStyle(.primary).lineSpacing(4)
                    .frame(maxWidth: .infinity, alignment: .leading).multilineTextAlignment(
                      .leading)
                  Image(systemName: row["editable"] as? Bool == true ? "pencil" : "lock")
                    .font(.caption).foregroundStyle(.tertiary)
                }.padding(.vertical, 6).contentShape(Rectangle())
              }.buttonStyle(.plain).disabled(row["editable"] as? Bool != true).id(i)
                .swipeActions {
                  if groupSize(i)>1 {
                    Button(ui("连续编辑"),systemImage:"text.alignleft"){editTogether(i)}.tint(.blue)
                  }
                }
              if i == 0 && groupSize(i)>1 {
                Button(ui("连续编辑，每段一行"),systemImage:"text.alignleft"){editTogether(i)}
                  .accessibilityIdentifier("word-flow")
              }
            }
          }.listStyle(.plain).onChange(of: offset) { proxy.scrollTo(0, anchor: .top) }
        }
      }
      let count = doc["total"] as? Int ?? 0
      HStack {
        Button(ui("上一组"), systemImage: "chevron.left") { list(offset - 80) }.disabled(offset == 0)
        Text("\(rows.isEmpty ? 0 : offset+1)–\(offset+rows.count) / \(count)").font(
          .footnote.monospacedDigit())
        Button(ui("下一组"), systemImage: "chevron.right") { list(offset + 80) }.disabled(
          offset + rows.count >= count)
        Spacer()
        if isSheet {
          Button(ui("新增单元格"), systemImage: "plus.square") {
            if scope.isEmpty {
              error = ui("请先选择一个工作表")
            } else {
              editItem(["id": 100000, "part": scope])
            }
          }.labelStyle(.titleAndIcon)
        }
      }.labelStyle(.iconOnly).padding(.horizontal).frame(minHeight: 44)
      Divider()
      HStack(spacing: 24) {
        Button(ui("撤销"), systemImage: "arrow.uturn.backward") { run("undo", [:], updated) }.disabled(
          doc["canUndo"] as? Bool != true)
        Button(ui("重做"), systemImage: "arrow.uturn.forward") { run("redo", [:], updated) }.disabled(
          doc["canRedo"] as? Bool != true)
        Spacer()
        Button(ui("导出 PDF")) { run("office_pdf", [:], publish) }.buttonStyle(.borderedProminent)
      }.labelStyle(.iconOnly).padding(.horizontal).padding(.vertical, 8)
    }
  }
  func findText(_ backward: Bool) {
    let query = search.trimmingCharacters(in: .whitespacesAndNewlines)
    guard pages > 0, !query.isEmpty else { return }
    let mode = fuzzy
    let repeated = lastMatch?.query == query && lastMatch?.fuzzy == mode && lastMatch?.page == page
    let start = repeated ? (page + (backward ? pages - 1 : 1)) % pages : page
    let parameters: Payload = ["page": start, "query": query, "backward": backward, "fuzzy": mode]
    call(next(doc, "find", parameters)) { answer in
      guard let target = answer["page"] as? Int else {
        error = ui("未找到匹配文字")
        return
      }
      lastMatch = (query, mode, target, answer["match"] as? String ?? "")
      panel = ""
      turn(target - page)
    }
  }
  func printCurrent(){
    run("print") { result in
      let finish = {
        let id=result["printId"] as? String ?? ""
        DispatchQueue.global(qos:.utility).async { _ = try? request(["op":"finishPrint","printId":id]) }
      }
      guard let path=result["path"] as? String,
            UIPrintInteractionController.isPrintingAvailable,
            UIPrintInteractionController.canPrint(URL(fileURLWithPath:path)) else {
        finish();error=ui("无法打印此文件，请检查打印服务或先解锁文件");return
      }
      let controller=UIPrintInteractionController.shared
      let info=UIPrintInfo(dictionary:nil)
      info.jobName=title
      info.outputType = .general
      controller.printInfo=info
      controller.printingItem=URL(fileURLWithPath:path)
      let completion:UIPrintInteractionController.CompletionHandler = { _,_,problem in
        finish();if problem != nil {error=ui("无法完成打印")}
      }
      if UIDevice.current.userInterfaceIdiom == .pad,
         let scene=UIApplication.shared.connectedScenes.compactMap({$0 as? UIWindowScene}).first(where:{$0.activationState == .foregroundActive}),
         let view=scene.keyWindow?.rootViewController?.view {
        let anchor=CGRect(x:view.bounds.maxX-72,y:view.safeAreaInsets.top+4,width:40,height:40)
        controller.present(from:anchor,in:view,animated:true,completionHandler:completion)
      } else {controller.present(animated:true,completionHandler:completion)}
    }
  }
  func publish(_ data: Payload) {
    guard let path = data["path"] as? String else { return }
    let staged = URL(fileURLWithPath: path)
    review = data["review"] as? [Payload] ?? []
    comparison = [data["originalImage"],data["resultImage"]].compactMap { $0 as? String }
    sizeBefore = (data["before"] as? NSNumber)?.int64Value
    sizeAfter = (data["bytes"] as? NSNumber)?.int64Value
    let sourceName = data["sourceName"] as? String ?? title
    let stem = String((sourceName as NSString).deletingPathExtension.prefix(48))
    let label = Tool.levels.first(where: { $0.0 == data["compression"] as? String })?.1
    let suffix =
      label.map { ui("-压缩-") + $0 }
      ?? (staged.pathExtension.lowercased() == (sourceName as NSString).pathExtension.lowercased()
        ? ui("-副本") : "")
    let name = stem + suffix + "." + staged.pathExtension
    let destination = staged.deletingLastPathComponent().appendingPathComponent(name)
    if !stem.isEmpty && !stem.contains("/")
      && (try? FileManager.default.moveItem(at: staged, to: destination)) != nil
    {
      share = destination
    } else {
      share = staged
    }
    warnings = (data["warnings"] as? [String] ?? []).joined(separator: "\n")
    outputID = nil
    if RecentFiles.enabled, let file = share {
      let row = ProcessedFile(id: UUID(), source: sourceName,
        operation: data["operation"] as? String ?? ui("导出副本"), output: file.lastPathComponent, date: Date())
      outputID = row.id
      Task { try? await RecentFiles.shared.record(row) }
    }
    sharing = true
  }
  var body: some View {
    NavigationStack {
      VStack(spacing: 0) {
        if doc.isEmpty {
          Toolbox(
            open: {
              queued = nil
              merging = false
              picking = true
            },
            scan: {scanning=true},
            join: {
              queued = nil
              panel = "协作"
            },
            recover: listRecoveries,
            reopen: reopen,
            create: { type in
              queued = nil
              call(["op": "create", "format": type]) { data in
                adopt(data)
                title = type == "docx" ? ui("新建文档.docx") : ui("新建表格.xlsx")
                dirty = true
                if type == "docx", let first = rows.first { editItem(first) }
              }
            }, choose: choose)
        } else if pages > 0 {
          ZStack {
            ScenicBackdrop()
            if let picture {
              PageCanvas(image: picture, page: page, turn: turn,
                         select: editMode && !hosting && !guest ? pickObject : nil)
            }
          }.frame(maxWidth: .infinity, maxHeight: .infinity)
          if quick.isEmpty {
            HStack(spacing: 6) {
              Button(ui("多选页面"),systemImage:"square.stack.3d.up") { batch = true }
                .frame(width:44,height:44).accessibilityIdentifier("batch-pages")
              Button(ui("上一页"), systemImage: "chevron.left") { turn(-1) }.disabled(page == 0).frame(
                width: 50, height: 44)
              Button {
                jump = String(page + 1)
                panel = "跳转到页面"
              } label: {
                Text("\(page+1) / \(pages)").font(.subheadline.weight(.medium)).monospacedDigit()
                  .frame(minWidth: 72, minHeight: 44)
              }.foregroundStyle(.primary)
              Button(ui("下一页"), systemImage: "chevron.right") { turn(1) }.disabled(page + 1 == pages)
                .frame(width: 50, height: 44)
            }.labelStyle(.iconOnly)
            if editMode { editStrip }
            if let tool = selected {
              ToolOptions(
                tool: tool, page: page, bytes: (doc["bytes"] as? NSNumber)?.int64Value, level: $level, target:$target,
                language: $language,
                cancel: { selected = nil },
                apply: { apply(tool) }
              )
              .disabled(picture == nil).transition(.opacity)
            }
            Divider()
            HStack(spacing: 0) {
              ActionButton(title: ui("查找"), symbol: "magnifyingglass") {
                run("text") {
                  extracted = $0["text"] as? String ?? ""
                  panel = "本页文字"
                }
              }
              ActionButton(title: editMode ? ui("完成") : ui("编辑"), symbol: editMode ? "checkmark" : "pencil.tip") {
                editHint = ui("点按页面中的文字或图片")
                selected = nil
                withAnimation(reduceMotion ? nil : .easeOut(duration:0.14)) { editMode.toggle() }
              }.accessibilityIdentifier("edit-mode")
              ActionButton(title: ui("协作"), symbol: "person.2") { panel = "协作" }
              ActionButton(title: ui("全部工具"), symbol: "square.grid.2x2.fill") { choosing = true }
                .accessibilityIdentifier("reader-tools").foregroundStyle(Color.accentColor)
            }.padding(.horizontal, 8).padding(.top, 4)
          }
        } else {
          officeView
        }
      }
      .disabled(!quick.isEmpty)
      .transition(.opacity)

      .toolbar(doc.isEmpty ? .hidden : .visible, for: .navigationBar)
      .toolbarTitleMenu {
        if !doc.isEmpty {
          Button(ui("预览和识别缓存"),systemImage:"internaldrive") {
            run("storage") { result in
              cacheLabel=ByteCountFormatter.string(fromByteCount:(result["cacheBytes"] as? NSNumber)?.int64Value ?? 0,countStyle:.file)
              showingCache=true
            }
          }
        }
      }
      .alert(ui("预览和识别缓存"),isPresented:$showingCache) {
        Button(ui("取消"),role:.cancel){}
        Button(ui("清理缓存")){run("storage",["clearCache":true]){_ in}}
      } message:{Text(cacheLabel)}
      .navigationTitle(doc.isEmpty ? "" : ((guest || hosting) && syncFailures > 0 ? ui("连接中断 · 自动重试") : title))
      .task(id: (guest || hosting) && scene == .active) {
        guard (guest || hosting) && scene == .active else { return }
        syncFailures = 0
        rapidUntil = Date().addingTimeInterval(3)
        while !Task.isCancelled {
          let rapid = syncFailures == 0 && Date() < rapidUntil && panel.isEmpty && busy.isEmpty
          let delay = rapid ? 65 : 650 * (1 << syncFailures)
          do { try await Task.sleep(for: .milliseconds(delay)) }
          catch { return }
          syncIfIdle()
        }
      }
      .navigationBarTitleDisplayMode(.inline)
      .toolbar {
        if !doc.isEmpty && quick.isEmpty {
          ToolbarItem(placement: .topBarLeading) {
            Button(ui("主页"), systemImage: "house") {
              if dirty || guest || hosting { closing = true } else { close() }
            }.accessibilityIdentifier("home")
            Button(ui("打开"), systemImage: "folder") {
              queued = nil
              merging = false
              if dirty || guest || hosting { replacing = true } else { picking = true }
            }
          }
          ToolbarItem(placement: .topBarTrailing) {
            Button(ui("打印"),systemImage:"printer",action:printCurrent).accessibilityIdentifier("print-document")
          }
          ToolbarItem(placement: .topBarTrailing) {
            Button(ui("导出副本"), systemImage: "square.and.arrow.up") { run("save", [:], publish) }
              .accessibilityLabel(ui("导出副本")).accessibilityIdentifier("export-document")
          }
        }
      }
      .safeAreaInset(edge:.bottom,spacing:0) {
        if !quick.isEmpty { quickEditor }
      }
      .sheet(isPresented:$scanning){
        ScanStudio { result in
          scanning=false;queued=nil;typingSource=result["documentId"] as? String ?? "";adopt(result);dirty=true;title=ui("扫描文档.pdf")
        }
      }
      .sheet(isPresented: $choosing, onDismiss: {
        if auxiliary != nil { picking = true }
      }) {
        NavigationStack {
          Toolbox(choose: choose).toolbar { Button(ui("完成")) { choosing = false } }
        }.presentationDetents([.large]).presentationDragIndicator(.visible)
      }
      .confirmationDialog(
        ui("请先导出要保留的副本，返回主页会关闭当前工作区"), isPresented: $closing, titleVisibility: .visible
      ) {
        Button(ui("导出副本")) { run("save", [:], publish) }
        Button(ui("放弃并关闭"), role: .destructive) { close() }
        Button(ui("取消"), role: .cancel) {}
      }
      .confirmationDialog(
        ui("当前工作区会关闭，请先导出需要保留的副本"), isPresented: $replacing, titleVisibility: .visible
      ) {
        Button(ui("放弃工作区并打开"), role: .destructive) { picking = true }
      }
      .fileImporter(
        isPresented: $picking,
        allowedContentTypes: allowedFiles, allowsMultipleSelection: false
      ) { result in
        defer { merging = false }
        switch result {
        case .success(let urls):
          guard let url = urls.first else { auxiliary = nil; queued = nil; return }
          if let tool = auxiliary {
            guard tool.formats.contains(url.pathExtension.lowercased()) else {
              error = tool.detail
              auxiliary = nil
              return
            }
            convert(tool,url)
          } else if let tool = queued, !merging, !tool.formats.contains(url.pathExtension.lowercased()) {
            error = tool.detail
            queued = nil
          } else if merging {
            call(next(doc, "merge", ["path": url.path]), access: url, then: publish)
          } else {
            open(url)
          }
        case .failure(let e):
          auxiliary = nil
          queued = nil
          error = e.localizedDescription
        }
      } onCancellation: {
        merging = false
        queued = nil
        auxiliary = nil
      }
      .sheet(isPresented:$batch,onDismiss:{
        if let args = pendingBatch {
          pendingBatch = nil
          run("export",args,publish)
        }
      }) {
        PageSelection(document:doc,page:page,count:pages) { kind, order, label in
          pendingBatch = ["kind":kind,"order":order,"label":label]
          batch = false
        }
      }
      .sheet(isPresented: $sharing) {
        if let share {
          ExportResult(file: share, message: warnings, before: sizeBefore, after: sizeAfter,
                       outputID: outputID, comparison:comparison, review:review,document:doc)
        }
      }
      .sheet(
        isPresented: Binding(
          get: { !panel.isEmpty },
          set: {
            if !$0 {
              if panel == "打开密码" { auxiliary = nil; auxiliaryURL = nil }
              panel = ""
              password = ""
            }
          })
      ) {
        NavigationStack {
          Form { controls }.environment(
            \.editMode, .constant(panel == "整理页面" ? .active : .inactive)
          )
          .navigationTitle(ui(panel)).navigationBarTitleDisplayMode(.inline)
          .toolbar {
            Button(ui("完成")) {
              if panel == "打开密码" { auxiliary = nil; auxiliaryURL = nil }
              panel = ""
              password = ""
            }
          }
          .disabled(!busy.isEmpty).overlay { progress }
          .alert(ui("无法完成"), isPresented: .constant(!error.isEmpty)) {
            Button(ui("好")) { error = "" }
          } message: {
            Text(ui(error))
          }
        }.presentationDetents(panel == "编辑文字与图片" || panel == "编辑内容" ? [.large] : [.medium, .large])
      }
    }
    .disabled(!busy.isEmpty).overlay { progress }
    .alert(ui("无法完成"), isPresented: .constant(!error.isEmpty && panel.isEmpty)) {
      Button(ui("好")) { error = "" }
    } message: {
      Text(ui(error))
    }
    .onAppear {
      #if targetEnvironment(simulator) && DEBUG
        if ProcessInfo.processInfo.environment["BPDF_PROBE"] == "1" {
          busy = "probe"
          DispatchQueue.global(qos: .userInitiated).async {
            runChecks()
            DispatchQueue.main.async { busy = "" }
          }
        }
      #endif
    }
  }
  @ViewBuilder var progress: some View {
    if !busy.isEmpty {
      HStack {
        ProgressView()
        Button(ui("取消")) { busy.withCString { bpdf_cancel($0) } }
      }
      .padding().background(.regularMaterial, in: .capsule)
    }
  }
  func exportButton(_ kind: String, _ options: Payload) -> some View {
    Button(ui("确认并导出")) {
      panel = ""
      var args = options
      args["kind"] = kind
      run("export", args, publish)
    }.accessibilityIdentifier("confirm-export")
  }
  func paragraph(_ kind: String, _ style: Payload = [:]) {
    run(
      "edit", ["id": item["id"] as? Int ?? -1, "kind": kind, "style": style, "text": ""], updated)
  }
  @ViewBuilder var paragraphMenu: some View {
    Menu(ui("段落排版"), systemImage: "text.alignleft") {
      Button(ui("左对齐")) { paragraph("paragraph_align", ["alignment": "left"]) }
      Button(ui("居中")) { paragraph("paragraph_align", ["alignment": "center"]) }
      Button(ui("右对齐")) { paragraph("paragraph_align", ["alignment": "right"]) }
      Button(ui("两端对齐")) { paragraph("paragraph_align", ["alignment": "both"]) }
      Divider()
      Button(ui("项目符号")) { paragraph("paragraph_list", ["list": "bullet"]) }
      Button(ui("编号列表")) { paragraph("paragraph_list", ["list": "decimal"]) }
      Button(ui("移除列表")) { paragraph("paragraph_list", ["list": "none"]) }
      Button(ui("删除整个段落"), role: .destructive) { paragraphDelete = true }
    }.disabled(
      value != item["text"] as? String || pointSize != 0 || !color.isEmpty
        || styles.values.contains(where: { $0 != 0 })
    )
    .confirmationDialog(ui("删除该段落及其中的对象？"), isPresented: $paragraphDelete) {
      Button(ui("删除整个段落"), role: .destructive) { paragraph("paragraph_delete") }
    }
  }
  @ViewBuilder var cellTools: some View {
    let label = (item["id"] as? Int == 100000 ? address : item["label"] as? String ?? "")
      .uppercased()
    let col = String(label.prefix(while: { $0.isLetter }))
    let row = Int(label.dropFirst(col.count)) ?? 0
    if !col.isEmpty && row > 1 {
      Menu(ui("上方单元格统计"), systemImage: "sum") {
        ForEach(["SUM", "AVERAGE", "COUNT", "MAX", "MIN"], id: \.self) { op in
          Button(op) {
            editingKind = "formula"
            value = "=\(op)(\(col)1:\(col)\(row-1))"
          }
        }
      }
    }
    if item["id"] as? Int != 100000 {
      Picker(ui("数字格式"), selection: $format) {
        Text(ui("保留")).tag("")
        Text(ui("常规")).tag("general")
        Text(ui("两位小数")).tag("decimal")
        Text(ui("千分位")).tag("thousands")
        Text(ui("百分比")).tag("percent")
        Text(ui("日期")).tag("date")
      }
      Picker(ui("单元格底色"), selection: $fill) {
        Text(ui("保留")).tag("")
        Text(ui("浅黄")).tag("#FFF2CC")
        Text(ui("浅蓝")).tag("#DBEAFE")
        Text(ui("浅绿")).tag("#DCFCE7")
      }
    }
  }
  @ViewBuilder var controls: some View {
    switch panel {
    case "恢复自动保存":
      if recoveries.isEmpty { Text(ui("没有待恢复的本机副本")) }
      ForEach(recoveries.indices, id: \.self) { i in
        let entry = recoveries[i]
        let key = entry["key"] as? String ?? ""
        let time = Date(timeIntervalSince1970: entry["modified"] as? Double ?? 0)
        Button { recover(key) } label: {
          Label((key as NSString).pathExtension.uppercased() + " · " + time.formatted(),
            systemImage: "doc.badge.clock")
        }
        Button(removing == key ? ui("确认永久删除") : ui("删除副本"), role: .destructive) {
          if removing == key {
            call(["op":"forgetRecovery","key":key]) { _ in removing = ""; listRecoveries() }
          } else { removing = key }
        }
      }
    case "编辑文字与图片":
      ObjectEditor(items: objects) { fields, url in
        var args = fields
        args["page"] = page
        call(next(doc, "editObject", args), access: url, then: updated)
      }
    case "跳转到页面":
      TextField("1 – \(pages)", text: $jump).keyboardType(.numberPad)
      Button(ui("前往")) {
        if let target = Int(jump) {
          panel = ""
          turn(target - 1 - page)
        }
      }.disabled(!(1...max(1, pages)).contains(Int(jump) ?? 0))
    case "整理页面":
      Menu(ui("快速导出")) {
        Button(ui("仅奇数页")) { panel = ""; run("export", ["kind":"odd"], publish) }
        Button(ui("仅偶数页")) { panel = ""; run("export", ["kind":"even"], publish) }.disabled(pages < 2)
        Button(ui("交错合并正面与逆序背面")) { panel = ""; run("export", ["kind":"duplex"], publish) }
      }
      Button(ui("全部倒序")) { order.reverse() }
      ForEach(order, id: \.self) { number in Text((inEnglish ? "Original page \(number)" : "原第 \(number) 页")) }.onMove { from, to in
        order.move(fromOffsets: from, toOffset: to)
      }
      exportButton("reorder", ["order": order])
    case "旋转页面":
      Picker(ui("顺时针"), selection: $angle) { ForEach([90, 180, 270], id: \.self) { Text("\($0)°") } }
        .pickerStyle(.segmented)
      exportButton("rotate", ["angle": angle])
    case "裁剪页面":
      Stepper((inEnglish ? "Crop per edge \(inset) pt" : "四边各裁剪 \(inset) pt"), value: $inset, in: 1...144)
      exportButton("crop", ["inset": inset])
    case "纸张尺寸":
      Picker(ui("尺寸"), selection: $sheetSize) {
        ForEach(["A4", "A5", "Letter"], id: \.self) { Text($0) }
      }.pickerStyle(.segmented)
      exportButton("resize", ["size": sheetSize])
    case "添加水印":
      TextField(ui("水印文字"), text: $watermark)
      Text((inEnglish ? "Opacity \(Int(opacity*100))%" : "不透明度 \(Int(opacity*100))%"))
      Slider(value: $opacity, in: 0.1...0.8, step: 0.05)
      exportButton("watermark", ["text": watermark, "opacity": opacity]).disabled(
        watermark.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || watermark.count > 48)
    case "移除水印":
      if marks.isEmpty {
        Text(ui("没有找到可单独移除的水印。与扫描图合并的内容会保留。"))
      } else {
        Text((inEnglish ? "Review \(marks.count) watermarks before removal." : "将移除 \(marks.count) 个独立水印，请核对影响范围。"))
        Text(ui("页码 ") + Set(marks).sorted().map(String.init).joined(separator: "、"))
        exportButton("remove_watermark", ["confirmed": marks])
      }
    case "协作":
      if guest || hosting {
        if hosting {
          Text(ui("邀请链接仅分享给信任的成员"))
          ShareLink(item: code) { Label(ui("分享邀请"), systemImage: "square.and.arrow.up") }
        }
        if guest {
          Text(ui("待确认操作加密保存在本机。使用同一邀请重新加入时会重试，冲突需手动核对。"))
            .font(.footnote).foregroundStyle(.secondary)
          Button(ui("查看待确认修改")) {
            run("draft") { data in
              let status: String
              switch data["status"] as? String {
              case "pending": status = ui("等待主持端确认。重新连接后会用原操作编号重试。")
              case "conflict": status = ui("请先核对并保存草稿内容，再提交新修改。")
              case "cleanup": status = ui("修改已确认，请检查本机存储空间以便清理草稿。")
              default: status = ui("没有待确认的修改")
              }
              roomDraft = status + ((data["text"] as? String).map { "\n\n" + $0 } ?? "")
            }
          }
          if let roomDraft { Text(roomDraft).textSelection(.enabled) }
        }
        Button(ui("同步修订")) {
          run(guest ? "sync" : "info") { data in
            syncFailures = 0
            if (data["revision"] as? Int ?? 0) > (doc["revision"] as? Int ?? 0) { dirty = true }
            panel = ""
            display(data)
          }
        }
        Button(ui("结束协作"), role: .destructive) {
          run("leave") { data in
            code = ""
            panel = ""
            display(data)
          }
        }
      } else if pages > 0 {
        TextField(ui("本机局域网 IP"), text: $ip).keyboardType(.numbersAndPunctuation)
        Button(ui("主持协作")) {
          run("host", ["ip": ip]) { data in
            code = data["code"] as? String ?? ""
            doc["hosting"] = true
          }
        }
      } else {
        TextField(ui("粘贴邀请"), text: $code, axis: .vertical).textInputAutocapitalization(.never)
          .autocorrectionDisabled()
        Button(ui("加入")) { call(["op": "join", "code": code], then: adopt) }
      }
    case "本页表单":
      if fields.isEmpty { Text(ui("本页没有可填写的文本字段")) }
      ForEach(fields.indices, id: \.self) { index in
        let f = fields[index]
        Button((f["label"] as? String ?? "") + " · " + (f["value"] as? String ?? "")) {
          item = f
          fieldValue = f["value"] as? String ?? ""
          panel = "填写字段"
        }
      }
    case "填写字段":
      TextField(ui("字段值"), text: $fieldValue)
      Button(ui("应用")) {
        run("widget", ["widget": item["id"] ?? -1, "value": fieldValue]) { data in
          panel = ""
          dirty = true
          fieldValue = ""
          display(data)
        }
      }
    case "打开密码", "加密副本":
      SecureField(ui("密码"), text: $password)
      Button(ui("确认")) {
        if panel == "打开密码", let auxiliary, let auxiliaryURL {
          panel = ""
          convert(auxiliary,auxiliaryURL)
        } else if panel == "打开密码", pending == nil, !recoveryKey.isEmpty {
          recover(recoveryKey)
        } else if panel == "打开密码", let pendingRecent {
          panel = ""
          let secret = password
          password = ""
          call(["op": "open", "password": secret, "convert": false], recent: pendingRecent, then: adopt)
        } else if panel == "打开密码", let pending {
          panel = ""
          open(pending)
        } else {
          panel = ""
          run("export", ["kind": "protect", "password": password], publish)
          password = ""
        }
      }.disabled(password.isEmpty)
    case "高亮本页文字":
      Section(ui("输入要标记的原文")) {
        TextField(ui("文字或短语"), text: $value).autocorrectionDisabled()
        Button(ui("高亮本页全部匹配文字")) {
          run("highlight", ["query": value]) { data in
            value = ""
            updated(data)
          }
        }.disabled(value.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
      }
      Text(ui("已有高亮的区域会跳过，扫描页需先识别文字。")).foregroundStyle(.secondary)
    case "本页文字":
      Section(ui("全文查找")) {
        Toggle(ui("模糊查找"), isOn: $fuzzy)
        if fuzzy {
          Text(ui("忽略空格和连字符，允许少量错字，最多 63 个字符。")).font(.footnote).foregroundStyle(.secondary)
        }
        TextField(ui("查找文字"), text: $search).submitLabel(.search).onSubmit {
          if !search.isEmpty { findText(false) }
        }
        HStack {
          Button(ui("上一个匹配页")) { findText(true) }
          Spacer()
          Button(ui("下一个匹配页")) { findText(false) }
        }.buttonStyle(.borderless).disabled(search.trimmingCharacters(in: .whitespaces).isEmpty)
      }
      Section((inEnglish ? "Page \(page+1)" : "第 \(page+1) 页")) {
        if let hit = lastMatch, hit.page == page, hit.query == search, hit.fuzzy == fuzzy {
          Text(hit.line).foregroundStyle(Color.accentColor).textSelection(.enabled)
        }
        Text(
          extracted.components(separatedBy: "\n").filter {
            fuzzy || search.isEmpty || $0.localizedCaseInsensitiveContains(search)
          }.joined(separator: "\n")
        ).textSelection(.enabled)
      }
    default:
      if panel == "编辑内容" {
        if isSheet {
          if item["id"] as? Int == 100000 {
            TextField(ui("单元格地址，例如 D12"), text: $address).textInputAutocapitalization(.characters)
          }
          Picker(ui("类型"), selection: $editingKind) {
            Text(ui("文字")).tag("text")
            Text(ui("数字")).tag("number")
            Text(ui("公式")).tag("formula")
          }.pickerStyle(.segmented)
        } else if isWord {
          Picker(ui("操作"), selection: $editingKind) {
            Text(ui("修改文字")).tag("text")
            Text(ui("插入段落")).tag("paragraph_after")
          }.pickerStyle(.segmented).onChange(of: editingKind) { _, _ in
            swap(&originalDraft, &value)
          }
        }
      }
      if panel == "编辑内容", let label = item["label"] as? String, !label.isEmpty {
        Label(isSheet ? label : ui("文字内容"), systemImage: isSheet ? "tablecells" : "textformat")
          .font(.subheadline.bold()).foregroundStyle(isSheet ? Color.green : Color.blue)
      }
      TextEditor(text: $value).frame(minHeight: 100)
        .font(isSheet ? .body.monospaced() : .body)
      if panel == "编辑内容" {
        if isSheet { cellTools }
        if isWord && editingKind == "text" { paragraphMenu }
        if !query.isEmpty && value.contains(query) && editingKind == "text" {
          TextField(ui("替换为"), text: $replacement)
          Button(ui("在当前草稿内替换")) { value = value.replacingOccurrences(of: query, with: replacement) }
            .disabled(
              replacement.utf8.count * value.utf8.count / max(1, query.utf8.count) > 32767
                || value.utf8.count > 32767)
        }
      }
      if panel == "编辑内容" && item["id"] as? Int != 100000 {
        DisclosureGroup(ui("文字格式")) {
          ForEach(["bold", "italic", "underline"], id: \.self) { key in
            Picker(
              ["bold": ui("加粗"), "italic": ui("斜体"), "underline": ui("下划线")][key]!,
              selection: Binding(get: { styles[key] ?? 0 }, set: { styles[key] = $0 })
            ) {
              Text(ui("保留")).tag(0)
              Text(ui("开启")).tag(1)
              Text(ui("关闭")).tag(2)
            }
          }
          Picker(ui("文字颜色"), selection: $color) {
            Text(ui("保留")).tag("")
            Text(ui("黑色")).tag("#111827")
            Text(ui("蓝色")).tag("#2563EB")
            Text(ui("红色")).tag("#DC2626")
            Text(ui("绿色")).tag("#15803D")
          }
          Picker(ui("字号"), selection: $pointSize) {
            Text(ui("保留")).tag(0)
            ForEach([9, 10, 11, 12, 14, 16, 18, 20, 22, 24, 28, 32, 36, 44, 48], id: \.self) { n in
              Text("\(n) pt").tag(n)
            }
          }
        }
      }
      Button(ui("应用")) {
        var args: Payload = ["text": value]
        if panel == "编辑内容" {
          args["id"] = item["id"]
          args["kind"] = editingKind
          var style: Payload = [:]
          if item["id"] as? Int == 100000 {
            style["address"] = address
            style["part"] = item["part"] as? String ?? scope
          }
          for (key, mode) in styles where mode != 0 { style[key] = mode == 1 }
          if pointSize > 0 { style["size"] = pointSize }
          if !color.isEmpty { style["color"] = color }
          if isSheet && !fill.isEmpty { style["fill"] = fill }
          if isSheet && !format.isEmpty { style["numberFormat"] = format }
          args["style"] = style
        }
        run(panel == "批注" ? "note" : "edit", args) { data in
          value = ""
          updated(data)
        }
      }
    }
  }
}
