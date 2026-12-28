import SwiftUI

enum SectionKind: String, CaseIterable {
  case pages = "整理页面"
  case export = "从 PDF 转换"
  case input = "文件转换"
  case optimize = "优化文档"
  case protect = "保护与处理"
  case edit = "阅读与编辑"
  var tint: Color {
    switch self {
    case .pages: return .indigo
    case .export: return .blue
    case .input: return .green
    case .optimize: return .orange
    case .protect: return .teal
    case .edit: return .purple
    }
  }
}

struct Tool: Identifiable, Equatable {
  let id: String
  private let sourceTitle: String
  var title: String { ui(sourceTitle) }
  let icon: String
  let group: SectionKind
  private let sourceDetail: String
  var detail: String { ui(sourceDetail) }
  let searchable: String
  static let aliases: [String:String] = resource("tool-terms") ?? [:]
  static func normalized(_ value: String) -> String {
    value.precomposedStringWithCompatibilityMapping.lowercased()
      .filter { !$0.isWhitespace && !"_./-".contains($0) }
  }
  init(_ id: String, _ title: String, _ icon: String, _ group: SectionKind, _ detail: String) {
    self.id = id
    self.sourceTitle = title
    self.icon = UIImage(systemName:icon) == nil ? "doc" : icon
    self.group = group
    self.sourceDetail = detail
    searchable = Self.normalized([title, detail, id, group.rawValue, Self.aliases[id] ?? ""].joined(separator:"|"))
  }
  var pageSpecific: Bool {
    [
      "blank_page", "file_images", "resize", "rotate", "delete", "extract", "crop", "png", "fields", "note",
      "text",
    ]
    .contains(id)
  }
  var formats: [String] {
    switch id {
    case "word_pdf": return ["docx"]
    case "ppt_pdf": return ["pptx"]
    case "excel_pdf": return ["xlsx"]
    case "ocr": return ["pdf", "png", "jpg", "jpeg"]
    case "images_pdf": return ["png", "jpeg", "jpg"]
    case "caj_pdf": return ["caj", "hn", "nh"]
    case "epub_pdf": return ["epub"]
    case "file_pdf", "file_images":
      return ["txt", "png", "jpg", "jpeg", "epub", "caj", "hn", "nh", "pdf", "docx", "pptx", "xlsx"]
    default: return ["pdf"]
    }
  }
  static func results(_ query:String, group: SectionKind?, allowed:[SectionKind]) -> [Tool] {
    let words = query.prefix(96).split(whereSeparator: { $0.isWhitespace }).map { normalized(String($0)) }
    return all.filter { tool in
      allowed.contains(tool.group) && (group == nil || group == tool.group) &&
        words.allSatisfy { $0.isEmpty || tool.searchable.contains($0) }
    }
  }
  static let all: [Tool] = [
    Tool("merge", "合并 PDF", "square.stack.3d.up", .pages, "在文末追加另一份 PDF。"),
    Tool("split", "拆分 PDF", "scissors", .pages, "每页单独保存，导出 ZIP 压缩包。"),
    Tool("rotate", "旋转页面", "rotate.right", .pages, "选择顺时针旋转角度。"),
    Tool("extract", "提取页面", "doc.on.doc", .pages, "将这一页单独导出为 PDF。"),
    Tool("delete", "删除页面", "trash", .pages, "导出不含此页的副本。"),
    Tool("reorder", "整理页面", "arrow.up.arrow.down", .pages, "拖动页码调整顺序，或将全部页面倒序。"),
    Tool("blank_page", "插入空白页", "doc.badge.plus", .pages, "在当前页后插入同尺寸空白页。"),
    Tool("page_numbers", "添加页码", "number.square", .pages, "从 1 开始，在每页底部居中添加可打印的页码批注。再次编号会更新 BPDF 页码，请预留页脚。"),
    Tool("resize", "调整页面尺寸", "rectangle.expand.vertical", .pages, "按比例缩放本页，适配 A4、A5 或 Letter。"),
    Tool("crop", "裁剪 PDF", "crop", .pages, "设置四边裁剪距离，原内容仍可恢复。"),
    Tool("to_docx", "PDF 转 Word", "doc.text", .export, "按原页布局重建文字和图片，扫描页自动识别。"),
    Tool("to_pptx", "PDF 转 PPT", "rectangle.on.rectangle", .export, "保留图片与可编辑文字框，扫描页自动识别。"),
    Tool("to_xlsx", "PDF 转 Excel", "tablecells", .export, "自动识别扫描表格，提取对齐的行列。"),
    Tool("png", "PDF 转图片", "photo", .export, "将所选页面导出为 PNG。"),
    Tool("pdfa", "PDF 转 PDF/A", "archivebox", .export, "生成 PDF/A-2b 归档副本，批注和表单将压平。"),
    Tool("to_txt", "PDF 转 TXT", "text.alignleft", .export, "提取全文，自动识别扫描页。"),
    Tool("to_md", "PDF 转 Markdown", "textformat", .export, "识别扫描页，保留标题、正文和图片。"),
    Tool("to_epub", "PDF 转 EPUB", "books.vertical", .export, "保留正文和图片，扫描页自动识别。"),
    Tool("word_pdf", "Word 转 PDF", "w.square", .input, "重排 DOCX 正文，图片和复杂布局可能丢失，请核对预览。"),
    Tool("ppt_pdf", "PPT 转 PDF", "p.square", .input, "按 PPTX 幻灯片重排文字，图形和动画可能丢失。"),
    Tool("excel_pdf", "Excel 转 PDF", "x.square", .input, "按 XLSX 工作表分栏排版，公式显示为表达式，图表不导出。"),
    Tool("images_pdf", "图片转 PDF", "photo.on.rectangle", .input, "支持单张 PNG 或 JPEG。"),
    Tool("epub_pdf", "EPUB 转 PDF", "book.closed", .input, "按阅读顺序重新分页。"),
    Tool("caj_pdf", "CAJ 转 PDF", "doc.richtext", .input, "支持标准 CAJ 和部分 HN、NH 文件。"),
    Tool("file_pdf", "文件转 PDF", "square.and.arrow.down", .input, "支持 TXT、PDF、PNG、JPEG、EPUB、CAJ/HN 和现代 Office 文件。Office 按文字重排，请核对图表。"),
    Tool("file_images", "文件转图片", "photo.stack", .input, "导出当前页 PNG。现代 Office 文件会按文字重排，请核对图表。"),
    Tool("compress", "压缩 PDF", "arrow.down.right.and.arrow.up.left", .optimize, "比较大小后再导出，原文件不变。"),
    Tool("ocr", "识别文字 · OCR", "text.viewfinder", .optimize, "识别 PDF、PNG 或 JPEG 中的中英文，生成可搜索的 PDF。表单和批注将转为图像。"),
    Tool("repair", "修复 PDF", "wrench.and.screwdriver", .optimize, "整理可恢复的文档结构。"),
    Tool("gray", "PDF 转黑白", "circle.lefthalf.filled", .optimize, "导出灰度位图，文字将无法选择。"),
    Tool("watermark", "添加水印", "drop", .protect, "给所有页面添加可单独移除的文字水印。"),
    Tool("remove_watermark", "移除水印", "eraser", .protect, "先检查可移除的独立水印和页码。"),
    Tool("protect", "保护 PDF", "lock", .protect, "使用打开密码保护新副本。"),
    Tool("unlock", "解锁 PDF", "lock.open", .protect, "使用已提供的密码解密副本。"),
    Tool("raster", "栅格化 PDF", "square.grid.3x3", .protect, "将页面转换为位图 PDF。"),
    Tool("clear_reviews", "清除笔记与高亮", "eraser.line.dashed", .protect, "导出移除全部页面便签和高亮的副本。保留表单、手绘及已压平标记，不能用作隐私脱敏。"),
    Tool("flatten", "压平 PDF", "square.3.layers.3d", .protect, "将批注与表单外观写入页面。"),
    Tool("fields", "填写表单", "checkmark.square", .edit, "填写可编辑的文本字段。"),
    Tool("note", "文字批注", "note.text.badge.plus", .edit, "在页面左上角添加批注。"),
    Tool("text", "查找文字", "text.magnifyingglass", .edit, "查找全文或复制本页文字。"),
  ]
  static let featured = ["compress", "to_docx", "merge", "to_xlsx"]
  static let byGroup = Dictionary(grouping: all, by: \.group)
  static let byID = Dictionary(uniqueKeysWithValues: all.map { ($0.id, $0) })
  static func shortcuts(_ saved: String) -> [Tool] {
    var seen = Set<String>()
    return (saved.split(separator: ",").map(String.init) + featured)
      .filter { seen.insert($0).inserted }.compactMap { byID[$0] }.prefix(4).map { $0 }
  }
  static var levels: [(String,String)] { [
    ("compress", ui("无损")), ("light", ui("大")), ("balanced", ui("中")), ("strong", ui("小")), ("tiny", ui("极小")),
  ] }
  var action: String {
    switch id {
    case "resize", "crop", "rotate", "watermark", "reorder": return ui("设置参数")
    case "remove_watermark": return ui("检查水印")
    case "merge": return ui("选择第二份 PDF")
    case "note", "protect": return ui("填写内容")
    case "fields", "text": return ui("查看")
    case "compress": return ui("开始压缩")
    default: return ui("导出副本")
    }
  }
}

extension SectionKind {
  var symbol: String {
    switch self {
    case .pages: return "square.stack.3d.up"
    case .export: return "arrow.up.doc"
    case .input: return "arrow.down.doc"
    case .optimize: return "wand.and.stars"
    case .protect: return "lock.shield"
    case .edit: return "pencil.and.outline"
    }
  }
  var subtitle: String {
    switch self {
    case .pages: return ui("合并、拆分、旋转与裁剪")
    case .export: return ui("Word、表格、图片与更多格式")
    case .input: return ui("将文档和图片转为 PDF")
    case .optimize: return ui("压缩、修复和文字识别")
    case .protect: return ui("密码、水印与压平")
    case .edit: return ui("全文查找、批注与表单")
    }
  }
}

struct Toolbox: View {
  var open: (() -> Void)?
  var scan: (() -> Void)?
  var join: (() -> Void)?
  var recover: (() -> Void)?
  var reopen: ((RecentFile) -> Void)?
  var create: ((String) -> Void)?
  let choose: (Tool) -> Void
  @State private var query = ""
  @Environment(\.skin) private var skin
  @State private var overlay: HomePanel?
  @State private var afterProfile: (() -> Void)?
  @State private var revision = 0
  @AppStorage("hideRecents") private var hideRecents = false
  @AppStorage("tourFinished") private var finished = false
  @State private var group: SectionKind?
  @Environment(\.accessibilityReduceMotion) var reduceMotion
  @Environment(\.dynamicTypeSize) var dynamicType
  @AppStorage("quickTools") private var pins = ""
  var groups: [SectionKind] { SectionKind.allCases }
  var surface: Color { skin.surface }
  var body: some View {
    ScrollViewReader { proxy in
      ScrollView {
        VStack(alignment: .leading, spacing: 20) {
          HStack {
            if let group {
              Button { self.group = nil; query = "" } label: { Image(systemName:"chevron.backward").frame(width:38,height:42).background(surface,in:Circle()) }
                .accessibilityLabel(ui("返回分类")).accessibilityIdentifier("categories")
              Text(ui(group.rawValue)).font(.title2.bold())
            } else {
              if open != nil {
                Button { overlay = .profile } label: { LocalAvatar(size: 40).frame(width: 44, height: 44) }
                  .accessibilityLabel(ui("我的")).accessibilityIdentifier("profile")
              }
              Text(open == nil ? ui("全部工具") : "Better PDF")
                .font(.system(size: 26, weight: .bold, design: .rounded))
                .lineLimit(1).minimumScaleFactor(0.65)
            }
            Spacer()
            if let create, group == nil {
              Menu {
                Button(ui("个性化主题"),systemImage:"paintpalette") { overlay = .appearance }
                Button(ui("新手教程"),systemImage:"book") { overlay = .guide }
                Button(ui("新建 Word 文档"),systemImage:"doc.badge.plus") { create("docx") }
                if let recover {
                  Button(ui("恢复自动保存"), systemImage: "clock.arrow.circlepath", action: recover)
                }
                Button(ui("新建 Excel 表格"),systemImage:"tablecells") { create("xlsx") }
              } label: {
                Image(systemName:"plus").font(.headline).frame(width:44,height:44).background(surface,in:Circle())
              }.accessibilityLabel(ui("新建")).accessibilityIdentifier("new-document")
            }
            if let join,group == nil {
              Button(action:join){Label(ui("协作"),systemImage:"person.2").font(.subheadline.weight(.medium)).padding(.horizontal,14).frame(minHeight:44).background(surface,in:.capsule)}
            }
          }.id("top")
          if let open,group == nil && query.isEmpty {
            Button(action:open) {
              HStack {
                VStack(alignment:.leading,spacing:6) {
                  Text(ui("打开文档")).font(.title.bold())
                  Text("PDF  ·  Word  ·  Excel  ·  PPT").font(.subheadline).opacity(0.9)
                  Spacer(minLength:17)
                  Label(ui("从设备中选择"),systemImage:"folder").font(.subheadline.weight(.medium))
                }
                Spacer()
                ZStack {
                  RoundedRectangle(cornerRadius:10).fill(.white.opacity(0.28)).frame(width:63,height:85).rotationEffect(.degrees(-12)).offset(x:-13,y:6)
                  VStack(alignment:.leading,spacing:6) {
                    ForEach(0..<3) { i in Capsule().fill(Color.indigo.opacity(0.22)).frame(width:CGFloat(44-i*6),height:4) }
                    Text("PDF").font(.subheadline.bold()).padding(.horizontal,10).padding(.vertical,5)
                      .background(Color(red:0.95,green:0.29,blue:0.37),in:.rect(cornerRadius:6)).offset(x:-17,y:3)
                  }.frame(width:66,height:88).background(.white,in:.rect(cornerRadius:10)).rotationEffect(.degrees(11))
                }.padding(.horizontal,12).accessibilityHidden(true)
              }.foregroundStyle(.white).padding(22).frame(minHeight:154)
              .background { ScenicHero().clipShape(.rect(cornerRadius:25)) }
            }.accessibilityIdentifier("open-document")
            if let scan {
              Button(action:scan) {
                HStack{Image(systemName:"document.viewfinder").foregroundStyle(.tint)
                  Text(ui("智能扫描")).font(.headline);Spacer()
                  Text(ui("拍摄 · 照片转 PDF")).font(.footnote).foregroundStyle(.secondary)
                  Image(systemName:"chevron.right").font(.footnote).foregroundStyle(.secondary)
                }.padding(.horizontal).frame(height:52).background(surface,in:.rect(cornerRadius:16))
              }.accessibilityIdentifier("scanner")
            }
          }
          HStack {
            Image(systemName:"magnifyingglass").foregroundStyle(.secondary)
            TextField(ui("搜索工具或格式"),text:$query).submitLabel(.search).onSubmit { if let tool = Tool.results(query, group:query.isEmpty ? group:nil,allowed:groups).first, !query.isEmpty { choose(tool) } }.textInputAutocapitalization(.never).autocorrectionDisabled().accessibilityIdentifier("tool-search")
            if !query.isEmpty { Button(ui("清空"),systemImage:"xmark.circle.fill"){query=""}.labelStyle(.iconOnly) }
          }.padding(.horizontal,15).frame(minHeight:48).background(surface,in:.rect(cornerRadius:15))
          if query.isEmpty && group == nil {
            if open != nil {
            LazyVGrid(columns:Array(repeating:GridItem(.flexible(),spacing:9),count:dynamicType.isAccessibilitySize ? 2 : 4),spacing:9) {
              ForEach(Tool.shortcuts(pins)) { t in
                Button { choose(t) } label: {
                  VStack(spacing:10) {
                    icon(t.icon,t.group.tint)
                    Text(["compress":ui("压缩"),"to_docx":ui("转 Word"),"merge":ui("合并"),"to_xlsx":ui("转 Excel")][t.id] ?? t.title)
                      .font(.subheadline.weight(.medium)).lineLimit(1).minimumScaleFactor(0.75)
                  }.frame(maxWidth:.infinity,minHeight:98).background(surface,in:.rect(cornerRadius:18))
                }.accessibilityIdentifier("tool-"+t.id)
              }
            }
            if let reopen, !hideRecents { RecentSection(reopen: reopen).id(revision) }
            }
            HStack {
              Text((inEnglish ? "All tools · \(Tool.all.count)" : "全部工具 · \(Tool.all.count)")).font(.title3.bold())
              Spacer()
              if open != nil {
                Button(ui("主题"),systemImage:"paintpalette") { overlay = .appearance }.foregroundStyle(.tint).frame(minHeight:44)
              }
            }
            ToolShelf(standalone: open == nil, shortcuts: Tool.shortcuts(pins).map(\.id),
                      inspect: { group = $0 }, choose: choose)
            if open != nil {
              Button(ui("新手教程"), systemImage:"book") { overlay = .guide }.foregroundStyle(.tint).frame(minHeight:44)
            }
          } else {
            let matches=Tool.results(query,group:query.isEmpty ? group:nil,allowed:groups)
            if matches.isEmpty { ContentUnavailableView.search(text:query) }
            LazyVStack(spacing:0){
              ForEach(matches){t in
                Button { choose(t) } label:{row(t.icon,t.group.tint,t.title,t.detail)}.accessibilityIdentifier("tool-"+t.id)
                if t != matches.last { Divider().padding(.leading,70) }
              }
            }.background(surface,in:.rect(cornerRadius:20))
          }
        }.buttonStyle(.plain).frame(maxWidth:720).padding(.horizontal,19).padding(.vertical,14)
          .onChange(of: group){proxy.scrollTo("top",anchor:.top)}
          .animation(reduceMotion ? nil : .easeOut(duration:0.16),value:group)
      }.scrollDismissesKeyboard(.immediately).background {
        if open != nil && group == nil && query.isEmpty {
          skin.bg.ignoresSafeArea()
        } else {
          ScenicBackdrop()
        }
      }
      .onAppear {
        if open != nil && !finished && !ProcessInfo.processInfo.arguments.contains("--ui-check") &&
          ProcessInfo.processInfo.environment["BPDF_PROBE"] != "1" && ProcessInfo.processInfo.environment["BPDF_UI_FIXTURE"] != "1" { overlay = .guide }
      }
      .sheet(item: $overlay, onDismiss: {
        revision += 1
        let action = afterProfile
        afterProfile = nil
        action?()
      }) { mode in
        switch mode {
        case .appearance: AppearancePanel()
        case .guide: TourPanel { finished=true; overlay=nil }.interactiveDismissDisabled()
        case .profile:
          ProfileView { route in
            afterProfile = {
              switch route {
              case .document(let file): reopen?(file)
              case .recovery: recover?()
              case .guide: overlay = .guide
              case .appearance: overlay = .appearance
              }
            }
            overlay = nil
          }
        }
      }
    }
  }
  func icon(_ s:String,_ c:Color)->some View{
    Image(systemName:s).font(.system(size:20,weight:.medium)).frame(width:43,height:43)
      .foregroundStyle(c).background(c.opacity(0.1),in:.rect(cornerRadius:13))
  }
  func row(_ symbol:String,_ c:Color,_ title:String,_ hint:String)->some View{
    HStack(spacing:13){
      icon(symbol,c)
      VStack(alignment:.leading,spacing:4){
        Text(title).font(.body.weight(.medium))
        Text(hint).font(.footnote).foregroundStyle(.secondary).multilineTextAlignment(.leading)
      }
      Spacer()
      Image(systemName:"chevron.forward").font(.footnote.weight(.semibold)).foregroundStyle(.tertiary)
    }.padding(.horizontal,15).padding(.vertical,14).contentShape(Rectangle())
  }
}

struct ToolOptions: View {
  let tool: Tool
  let page: Int
  let bytes: Int64?
  @Binding var level: String
  @Binding var target: String
  @State private var custom = ""
  @State private var entering = false
  private var valid: Bool {
    guard let n = Double(custom.replacingOccurrences(of:",",with:".")) else { return false }
    return (0.01...2048).contains(n)
  }
  @Binding var language: String
  let cancel: () -> Void
  let apply: () -> Void
  var body: some View {
    VStack(alignment: .leading, spacing: 9) {
      HStack {
        Label(tool.title, systemImage: tool.icon).font(.headline)
        Spacer()
        if tool.pageSpecific { Text((inEnglish ? "Page \(page+1)" : "第 \(page+1) 页")).font(.caption) }
        Button(ui("取消"), systemImage: "xmark.circle.fill", action: cancel).labelStyle(.iconOnly)
          .foregroundStyle(.secondary)
      }
      if tool.id != "compress" {
        Text(tool.detail).font(.subheadline).foregroundStyle(.secondary)
      } else {
        HStack {
          Text(ui("输出大小")).font(.subheadline.weight(.medium))
          Spacer()
          if let bytes {
            Text(ui("原件 ") + ByteCountFormatter.string(fromByteCount: bytes, countStyle: .file)).font(
              .footnote
            ).foregroundStyle(.secondary).accessibilityIdentifier("source-size")
          }
        }
        Menu {
          Button(ui("不限")) { target = "" }
          ForEach(["2","5","10"],id: \.self) { n in Button(n+" MB") { target = n } }
          Button(ui("自定义…")) { custom = target; entering = true }
        } label: {
          Label(ui("文件上限 · ") + (target.isEmpty ? ui("不限") : target+" MB"), systemImage:"chevron.down.circle")
        }.alert(ui("文件上限（0.01–2048 MB）"),isPresented:$entering) {
          TextField("MB",text:$custom).keyboardType(.decimalPad)
          Button(ui("取消"),role:.cancel) {}
          Button(ui("确定")) { target = custom.replacingOccurrences(of:",",with:".") }.disabled(!valid)
        }
        if !target.isEmpty { Text(ui("从无损尝试到所选档位，未达标会提示。")).font(.caption) }
        Picker(ui("输出大小"), selection: $level) {
          ForEach(Tool.levels, id: \.0) { entry in Text(entry.1).tag(entry.0) }
        }.pickerStyle(.segmented)
        Text(
          [
            "compress": ui("保留原图质量，文件大小可能不变。"), "light": ui("保留更多图片细节，适合打印。"),
            "balanced": ui("兼顾画质和大小，适合日常阅读。"), "strong": ui("进一步缩小图片，适合分享。"), "tiny": ui("优先减小体积，小字可能模糊。"),
          ][level] ?? ""
        ).font(.footnote).foregroundStyle(.secondary)
      }
      if tool.id == "ocr" || tool.id.hasPrefix("to_") {
        HStack {
          Text(ui("扫描页识别")).font(.subheadline)
          Spacer()
          Picker(ui("扫描页识别"), selection: $language) {
            Text(ui("自动")).tag("auto")
            Text(ui("简体中文 + 英文")).tag("chi_sim+eng")
            Text(ui("繁體中文 + 英文")).tag("chi_tra+eng")
            Text(ui("英文")).tag("eng")
          }.labelsHidden()
        }
      }
      Button(action: apply) { Text(tool.action).frame(maxWidth: .infinity) }.buttonStyle(
        .borderedProminent
      ).controlSize(.large).accessibilityIdentifier("apply-" + tool.id)
    }.padding().background(.regularMaterial)
  }
}

private struct ToolShelf: View {
  let standalone: Bool
  let shortcuts: [String]
  let inspect: (SectionKind) -> Void
  let choose: (Tool) -> Void
  @Environment(\.skin) private var skin
  @Environment(\.dynamicTypeSize) private var type
  var body: some View {
    LazyVStack(spacing: 18) {
      ForEach(SectionKind.allCases,id: \.self) { group in
        let tools = Tool.byGroup[group] ?? []
        VStack(spacing: 6) {
          Button { inspect(group) } label: {
            HStack {
              Text(ui(group.rawValue)).font(.headline)
              Text(String(tools.count)).foregroundStyle(.secondary).font(.caption)
              Spacer()
              Image(systemName: "chevron.right").font(.footnote).foregroundStyle(.secondary)
            }.padding(.horizontal,14).frame(minHeight: 44).contentShape(Rectangle())
          }.accessibilityIdentifier("group-"+group.symbol)
          if standalone && group == .input {
            Text(ui("另选文件转换，当前文档不变。文件转图片导出首页。"))
              .font(.footnote).foregroundStyle(.secondary).padding(.horizontal,12)
          }
          LazyVGrid(columns: [GridItem(.adaptive(minimum: type.isAccessibilitySize ? 155 : 91),spacing: 4)], spacing: 6) {
            ForEach(tools) { tool in
              Button { choose(tool) } label: {
                VStack(spacing: 6) {
                  Image(systemName:tool.icon).font(.system(size:20,weight:.medium)).foregroundStyle(group.tint)
                    .frame(width:36,height:36).background(group.tint.opacity(0.10), in:.rect(cornerRadius:11))
                  Text(tool.title).font(.footnote).lineLimit(2).minimumScaleFactor(0.8)
                    .multilineTextAlignment(.center).frame(minHeight: 31,alignment:.top)
                }.frame(maxWidth:.infinity).contentShape(Rectangle())
              }.accessibilityHint(tool.detail)
                .accessibilityIdentifier((!standalone && shortcuts.contains(tool.id) ? "shelf-" : "tool-") + tool.id)
            }
          }.padding(.horizontal,6).padding(.bottom,8)
        }.background(skin.surface, in:.rect(cornerRadius:20))
      }
    }
  }
}
