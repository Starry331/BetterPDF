import SwiftUI

enum SectionKind: String, CaseIterable {
  case pages = "整理 PDF"
  case export = "从 PDF 转换"
  case input = "文件转换"
  case optimize = "优化 PDF"
  case protect = "保护 PDF"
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
  let title: String
  let icon: String
  let group: SectionKind
  let detail: String
  init(_ id: String, _ title: String, _ icon: String, _ group: SectionKind, _ detail: String) {
    self.id = id
    self.title = title
    self.icon = icon
    self.group = group
    self.detail = detail
  }
  var pageSpecific: Bool {
    [
      "file_images", "resize", "rotate", "delete", "extract", "crop", "png", "fields", "note",
      "text",
    ]
    .contains(id)
  }
  var formats: [String] {
    switch id {
    case "word_pdf": return ["docx"]
    case "ppt_pdf": return ["pptx"]
    case "excel_pdf": return ["xlsx"]
    case "images_pdf": return ["png", "jpeg", "jpg"]
    case "caj_pdf": return ["caj", "hn", "nh"]
    case "epub_pdf": return ["epub"]
    case "file_pdf", "file_images":
      return ["txt", "png", "jpg", "jpeg", "epub", "caj", "hn", "nh", "pdf", "docx", "pptx", "xlsx"]
    default: return ["pdf"]
    }
  }
  func matches(_ query: String) -> Bool {
    let term = query.trimmingCharacters(in: .whitespacesAndNewlines)
    return term.isEmpty
      || [title, id, detail, group.rawValue].contains { $0.localizedCaseInsensitiveContains(term) }
  }
  static let all: [Tool] = [
    Tool("merge", "合并 PDF", "square.stack.3d.up", .pages, "在文末追加另一份 PDF。"),
    Tool("split", "拆分 PDF", "scissors", .pages, "每页单独保存，导出 ZIP 压缩包。"),
    Tool("rotate", "旋转页面", "rotate.right", .pages, "选择顺时针旋转角度。"),
    Tool("extract", "提取页面", "doc.on.doc", .pages, "将这一页单独导出为 PDF。"),
    Tool("delete", "删除页面", "trash", .pages, "导出不含此页的副本。"),
    Tool("reorder", "整理页面", "arrow.up.arrow.down", .pages, "拖动页码调整顺序，或将全部页面倒序。"),
    Tool("resize", "调整尺寸", "rectangle.expand.vertical", .pages, "按比例缩放本页，适配 A4、A5 或 Letter。"),
    Tool("crop", "裁剪页面", "crop", .pages, "设置四边裁剪距离，原内容仍可恢复。"),
    Tool("to_docx", "PDF 转 Word", "doc.text", .export, "按原页布局重建文字和图片，扫描页自动识别。"),
    Tool("to_pptx", "PDF 转 PPT", "rectangle.on.rectangle", .export, "保留图片与可编辑文字框，扫描页自动识别。"),
    Tool("to_xlsx", "PDF 转 Excel", "tablecells", .export, "自动识别扫描表格，提取对齐的行列。"),
    Tool("png", "PDF 转图片", "photo", .export, "将所选页面导出为 PNG。"),
    Tool("pdfa", "PDF 转 PDF/A", "archivebox", .export, "生成 PDF/A-2b 归档副本，批注和表单将压平。"),
    Tool("to_txt", "PDF 转 TXT", "text.alignleft", .export, "提取全文，自动识别扫描页。"),
    Tool("to_md", "转 Markdown", "text.badge.star", .export, "识别扫描页，保留标题、正文和图片。"),
    Tool("to_epub", "PDF 转 EPUB", "books.vertical", .export, "保留正文和图片，扫描页自动识别。"),
    Tool("word_pdf", "Word 转 PDF", "doc.text", .input, "重排 DOCX 正文，图片和复杂布局可能丢失，请核对预览。"),
    Tool("ppt_pdf", "PPT 转 PDF", "rectangle.on.rectangle", .input, "按 PPTX 幻灯片重排文字，图形和动画可能丢失。"),
    Tool("excel_pdf", "Excel 转 PDF", "tablecells", .input, "按 XLSX 工作表分栏排版，公式显示为表达式，图表不导出。"),
    Tool("images_pdf", "图片转 PDF", "photo.on.rectangle", .input, "支持单张 PNG 或 JPEG。"),
    Tool("epub_pdf", "EPUB 转 PDF", "book.closed", .input, "按阅读顺序重新分页。"),
    Tool("caj_pdf", "CAJ 转 PDF", "doc.richtext", .input, "支持标准 CAJ 和部分 HN、NH 文件。"),
    Tool("file_pdf", "文件转 PDF", "doc.badge.arrow.up", .input, "支持 TXT、PDF、PNG、JPEG、EPUB、CAJ/HN 和现代 Office 文件。Office 按文字重排，请核对图表。"),
    Tool("file_images", "文件转图片", "photo", .input, "导出当前页 PNG。现代 Office 文件会按文字重排，请核对图表。"),
    Tool("compress", "压缩 PDF", "arrow.down.right.and.arrow.up.left", .optimize, "比较大小后再导出，原文件不变。"),
    Tool("ocr", "文字识别 OCR", "text.viewfinder", .optimize, "在本机识别中英文，生成可搜索的 PDF。表单和批注将转为图像。"),
    Tool("repair", "修复 PDF", "wrench.and.screwdriver", .optimize, "整理可恢复的文档结构。"),
    Tool("gray", "转黑白", "circle.lefthalf.filled", .optimize, "导出灰度位图，文字将无法选择。"),
    Tool("watermark", "添加水印", "drop", .protect, "给所有页面添加可单独移除的文字水印。"),
    Tool("remove_watermark", "移除水印", "eraser", .protect, "先检查可移除的独立水印和页码。"),
    Tool("protect", "加密 PDF", "lock", .protect, "使用打开密码保护新副本。"),
    Tool("unlock", "解锁 PDF", "lock.open", .protect, "使用已提供的密码解密副本。"),
    Tool("raster", "栅格化", "square.grid.3x3", .protect, "将页面转换为位图 PDF。"),
    Tool("flatten", "压平 PDF", "square.3.layers.3d", .protect, "将批注与表单外观写入页面。"),
    Tool("fields", "填写表单", "checkmark.square", .edit, "填写可编辑的文本字段。"),
    Tool("note", "文字批注", "note.text.badge.plus", .edit, "在页面左上角添加批注。"),
    Tool("text", "查找文字", "text.magnifyingglass", .edit, "提取和搜索本页文字。"),
  ]
  static let featured = ["compress", "merge", "to_docx", "split"]
  static let levels = [
    ("compress", "无损"), ("light", "大"), ("balanced", "中"), ("strong", "小"), ("tiny", "极小"),
  ]
  var action: String {
    switch id {
    case "resize", "crop", "rotate", "watermark", "reorder": return "设置参数"
    case "remove_watermark": return "检查水印"
    case "merge": return "选择第二份 PDF"
    case "note", "protect": return "填写内容"
    case "fields", "text": return "查看"
    case "compress": return "开始压缩"
    default: return "导出副本"
    }
  }
}

struct Toolbox: View {
  var open: (() -> Void)?
  var join: (() -> Void)?
  let choose: (Tool) -> Void
  @State private var query = ""
  @State private var group: SectionKind?
  @Environment(\.accessibilityReduceMotion) var reduceMotion
  @Environment(\.dynamicTypeSize) var dynamicType
  var groups: [SectionKind] { SectionKind.allCases.filter { open != nil || $0 != .input } }
  var matches: [Tool] {
    Tool.all.filter {
      groups.contains($0.group) && $0.matches(query) && (group == nil || $0.group == group)
    }
  }
  var colors: Color { Color(uiColor: .secondarySystemGroupedBackground) }
  var columns: [GridItem] {
    [GridItem(.adaptive(minimum: dynamicType.isAccessibilitySize ? 285 : 155), spacing: 10)]
  }
  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 18) {
        if let open {
          HStack(spacing: 12) {
            Image(
              uiImage: UIImage(
                contentsOfFile: Bundle.main.path(forResource: "Brand", ofType: "png") ?? "")
                ?? UIImage()
            )
            .resizable().frame(width: 52, height: 52)
            VStack(alignment: .leading, spacing: 2) {
              Text("Better PDF").font(.system(size: 30, weight: .bold, design: .rounded))
              Text("Make PDF better").font(.subheadline).foregroundStyle(.secondary)
            }
            Spacer()
            if let join {
              Button(action: join) { Label("协作", systemImage: "person.2").font(.subheadline) }
                .buttonStyle(.bordered)
            }
          }
          Button(action: open) {
            Label("打开文档", systemImage: "folder").frame(maxWidth: .infinity).fontWeight(.semibold)
          }.buttonStyle(.borderedProminent).controlSize(.large).accessibilityIdentifier(
            "open-document")
        }
        VStack(alignment: .leading, spacing: 12) {
          HStack {
            Text("全部工具").font(.title2.bold())
            Spacer()
            Text("\(matches.count) 项").font(.subheadline.monospacedDigit()).foregroundStyle(
              .secondary)
          }
          HStack(spacing: 9) {
            Image(systemName: "magnifyingglass").foregroundStyle(.secondary)
            TextField("搜索工具或格式", text: $query).textInputAutocapitalization(.never)
              .autocorrectionDisabled()
              .accessibilityIdentifier("tool-search")
            if !query.isEmpty {
              Button("清空", systemImage: "xmark.circle.fill") { query = "" }.labelStyle(.iconOnly)
            }
          }.padding(.horizontal, 13).frame(minHeight: 46).background(
            colors, in: .rect(cornerRadius: 14))
          ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
              filter("全部", nil)
              ForEach(groups, id: \.self) { g in filter(g.rawValue, g) }
            }
          }
        }
        if matches.isEmpty {
          ContentUnavailableView.search(text: query)
        } else {
          if group == nil && query.isEmpty {
            let common = Tool.featured.compactMap { id in Tool.all.first { $0.id == id } }
            if dynamicType > .large {
              grid(common, title: "常用")
            } else {
              LazyVGrid(
                columns: Array(repeating: GridItem(.flexible(), spacing: 8), count: 4), spacing: 8
              ) {
                ForEach(common) { tool in
                  Button {
                    choose(tool)
                  } label: {
                    VStack(spacing: 8) {
                      Image(systemName: tool.icon).font(.system(size: 22, weight: .medium))
                        .foregroundStyle(tool.group.tint)
                      Text(tool.title).font(.caption.weight(.medium)).lineLimit(1)
                        .minimumScaleFactor(0.8)
                    }.frame(maxWidth: .infinity, minHeight: 80).background(
                      colors, in: .rect(cornerRadius: 16))
                  }.buttonStyle(.plain).accessibilityIdentifier("tool-" + tool.id)
                    .accessibilityHint(tool.detail)
                }
              }
            }
          }
          ForEach(groups, id: \.self) { g in
            let tools = matches.filter {
              $0.group == g && !(group == nil && query.isEmpty && Tool.featured.contains($0.id))
            }
            if !tools.isEmpty { grid(tools, title: g.rawValue) }
          }
        }
        Text("iOS · 引擎验证版").font(.footnote).foregroundStyle(.secondary).frame(maxWidth: .infinity)
          .padding(.vertical)
      }.frame(maxWidth: 780).padding(.horizontal, 18).padding(.vertical, 16)
        .animation(reduceMotion ? nil : .easeOut(duration: 0.14), value: group)
    }.scrollDismissesKeyboard(.immediately).background(Color(uiColor: .systemGroupedBackground))
  }
  func filter(_ title: String, _ option: SectionKind?) -> some View {
    Button {
      group = option
    } label: {
      Text(title).font(.subheadline.weight(.medium)).padding(.horizontal, 14).frame(minHeight: 40)
        .foregroundStyle(group == option ? .white : Color.primary)
        .background(group == option ? Color.accentColor : colors, in: .capsule)
    }.accessibilityAddTraits(group == option ? .isSelected : [])
  }
  func grid(_ tools: [Tool], title: String) -> some View {
    VStack(alignment: .leading, spacing: 10) {
      Text(title).font(.headline)
      LazyVGrid(columns: columns, spacing: 10) {
        ForEach(tools) { tool in
          Button {
            choose(tool)
          } label: {
            HStack(spacing: 9) {
              Image(systemName: tool.icon).font(.system(size: 16, weight: .medium)).frame(
                width: 33, height: 33
              )
              .foregroundStyle(tool.group.tint).background(
                tool.group.tint.opacity(0.11), in: .rect(cornerRadius: 10))
              Text(tool.title).font(.subheadline.weight(.medium)).foregroundStyle(.primary)
                .lineLimit(2).minimumScaleFactor(0.8).multilineTextAlignment(.leading)
              Spacer(minLength: 0)
            }.padding(.horizontal, 11).frame(minHeight: 62).background(
              colors, in: .rect(cornerRadius: 16))
          }.buttonStyle(.plain).accessibilityIdentifier("tool-" + tool.id).accessibilityHint(
            tool.detail)
        }
      }
    }
  }
}

struct ToolOptions: View {
  let tool: Tool
  let page: Int
  let bytes: Int64?
  @Binding var level: String
  @Binding var language: String
  let cancel: () -> Void
  let apply: () -> Void
  var body: some View {
    VStack(alignment: .leading, spacing: 9) {
      HStack {
        Label(tool.title, systemImage: tool.icon).font(.headline)
        Spacer()
        if tool.pageSpecific { Text("第 \(page+1) 页").font(.caption) }
        Button("取消", systemImage: "xmark.circle.fill", action: cancel).labelStyle(.iconOnly)
          .foregroundStyle(.secondary)
      }
      if tool.id != "compress" {
        Text(tool.detail).font(.subheadline).foregroundStyle(.secondary)
      } else {
        HStack {
          Text("输出大小").font(.subheadline.weight(.medium))
          Spacer()
          if let bytes {
            Text("原件 " + ByteCountFormatter.string(fromByteCount: bytes, countStyle: .file)).font(
              .footnote
            ).foregroundStyle(.secondary).accessibilityIdentifier("source-size")
          }
        }
        Picker("输出大小", selection: $level) {
          ForEach(Tool.levels, id: \.0) { entry in Text(entry.1).tag(entry.0) }
        }.pickerStyle(.segmented)
        Text(
          [
            "compress": "保留原图质量，文件大小可能不变。", "light": "保留更多图片细节，适合打印。",
            "balanced": "兼顾画质和大小，适合日常阅读。", "strong": "进一步缩小图片，适合分享。", "tiny": "优先减小体积，小字可能模糊。",
          ][level] ?? ""
        ).font(.footnote).foregroundStyle(.secondary)
      }
      if tool.id.hasPrefix("to_") {
        HStack {
          Text("扫描页识别").font(.subheadline)
          Spacer()
          Picker("扫描页识别", selection: $language) {
            Text("自动").tag("auto")
            Text("简体中文 + 英文").tag("chi_sim+eng")
            Text("繁體中文 + 英文").tag("chi_tra+eng")
            Text("英文").tag("eng")
          }.labelsHidden()
        }
      }
      Button(action: apply) { Text(tool.action).frame(maxWidth: .infinity) }.buttonStyle(
        .borderedProminent
      ).controlSize(.large).accessibilityIdentifier("apply-" + tool.id)
    }.padding().background(.regularMaterial)
  }
}
