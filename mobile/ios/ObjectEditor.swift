import SwiftUI
import UniformTypeIdentifiers

struct ObjectEditor: View {
  let items: [Payload]
  let apply: (Payload, URL?) -> Void
  @State private var selection: Int?
  @State private var text = ""
  @State private var size = 0.0
  @State private var scale = 100.0
  @State private var dx = 0
  @State private var dy = 0
  @State private var picking = false
  @State private var photo: URL?
  @State private var deleting = false
  @State private var filter = ""
  @State private var importError = false
  init(items: [Payload], apply: @escaping (Payload, URL?) -> Void) {
    self.items = items
    self.apply = apply
    if items.count == 1 {
      _selection = State(initialValue: 0)
      _text = State(initialValue: items[0]["text"] as? String ?? "")
      _size = State(initialValue: items[0]["size"] as? Double ?? 12)
    }
  }
  var body: some View {
    if let selection {
      let row = items[selection]
      let image = row["kind"] as? String == "image"
      Section {
        if items.count > 1 { Button(ui("返回对象列表"), systemImage: "chevron.left") { self.selection = nil } }
        if image {
          Button(photo?.lastPathComponent ?? ui("替换图片"), systemImage: "photo") { picking = true }
            .fileImporter(isPresented: $picking, allowedContentTypes: [.png, .jpeg]) { result in
              do { photo = try result.get() } catch { importError = true }
            }
            .alert(ui("图片读取失败"), isPresented: $importError) { Button(ui("好")) {} }
          LabeledContent(ui("缩放"), value: "\(Int(scale))%")
          Slider(value: $scale, in: 5...300, step: 5)
          Stepper((inEnglish ? "Horizontal offset \(dx) pt" : "水平偏移  \(dx) pt"), value: $dx, in: -2000...2000, step: 5)
          Stepper((inEnglish ? "Vertical offset \(dy) pt" : "垂直偏移  \(dy) pt"), value: $dy, in: -2000...2000, step: 5)
        } else {
          TextField(ui("修改此行"), text: $text, axis: .vertical).lineLimit(2...6)
          Stepper("\(ui("字号"))  \(size, specifier: "%.1f") pt", value: $size, in: 4...144, step: 0.5)
          Text(ui("使用替代字体。修改后请核对换行、字距与相邻内容。")).font(.footnote).foregroundStyle(.secondary)
        }
      }
      Section {
        Button(ui("应用修改"), systemImage: "checkmark") {
          var args: Payload = [
            "id": row["id"] as? Int ?? selection, "kind": image ? "image" : "text",
            "text": text, "size": size, "dx": dx, "dy": dy, "scale": scale / 100,
          ]
          if let photo { args["path"] = photo.path }
          apply(args, photo)
        }.disabled(!image && text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
        Button(ui("删除此对象"), role: .destructive) { deleting = true }
          .confirmationDialog(ui("确定删除此对象？"), isPresented: $deleting) {
            Button(ui("删除"), role: .destructive) {
              apply(["id": row["id"] as? Int ?? selection, "kind": image ? "image" : "text", "delete": true], nil)
            }
          }
      }
    } else {
      if items.isEmpty {
        ContentUnavailableView(ui("未找到可编辑对象"), systemImage: "doc.text.magnifyingglass")
      } else {
        TextField(ui("筛选本页文字或图片"), text: $filter)
        ForEach(items.indices, id: \.self) { index in
          let row = items[index]
          let image = row["kind"] as? String == "image"
          let title =
            image
            ? "\(ui("图片  "))\(row["width"] as? Int ?? 0) × \(row["height"] as? Int ?? 0) \(ui("   ·   距顶部 "))\(row["y"] as? Int ?? 0) pt"
            : (row["text"] as? String ?? "")
          if filter.isEmpty || title.localizedCaseInsensitiveContains(filter) {
            Button {
              text = image ? "" : title
              size = row["size"] as? Double ?? 12
              dx = 0
              dy = 0
              scale = 100
              photo = nil
              selection = index
            } label: {
              Label(title, systemImage: image ? "photo" : "text.alignleft").lineLimit(3)
                .foregroundStyle(.primary)
            }
          }
        }
      }
    }
  }
}
