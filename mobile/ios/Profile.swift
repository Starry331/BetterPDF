// SPDX-License-Identifier: AGPL-3.0-only
import SwiftUI
import PhotosUI
import ImageIO
import UniformTypeIdentifiers

private struct Portrait: Transferable {
  let jpeg: Data
  static var transferRepresentation: some TransferRepresentation {
    FileRepresentation(importedContentType: .image) { file in
      guard let source = CGImageSourceCreateWithURL(file.file as CFURL, nil),
            let image = CGImageSourceCreateThumbnailAtIndex(source, 0, [
              kCGImageSourceCreateThumbnailFromImageAlways: true,
              kCGImageSourceCreateThumbnailWithTransform: true,
              kCGImageSourceThumbnailMaxPixelSize: 512
            ] as CFDictionary),
            let jpeg = UIImage(cgImage: image).jpegData(compressionQuality: 0.87)
      else { throw Problem(ui("无法打开图片")) }
      return Portrait(jpeg: jpeg)
    }
  }
}

private actor AvatarStore {
  static let shared = AvatarStore()
  private var file: URL { URL.applicationSupportDirectory.appending(path: "avatar.jpg") }
  func read() -> Data? { try? Data(contentsOf: file) }
  func replace(with data: Data?) throws {
    if let data {
      try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
      var url = file
      try data.write(to: url, options: [.atomic, .completeFileProtection])
      var flags = URLResourceValues()
      flags.isExcludedFromBackup = true
      try url.setResourceValues(flags)
    } else if FileManager.default.fileExists(atPath: file.path) {
      try FileManager.default.removeItem(at: file)
    }
  }
}

struct LocalAvatar: View {
  let size: CGFloat
  @AppStorage("avatarRevision") private var revision = 0
  @Environment(\.skin) private var skin
  @State private var picture: UIImage?
  var body: some View {
    ZStack {
      if let picture {
        Image(uiImage: picture).resizable().scaledToFill()
      } else {
        LinearGradient(colors: [skin.accent.opacity(0.26),skin.accent.opacity(0.11)],
                       startPoint: .topLeading, endPoint: .bottomTrailing)
        Image(systemName: "person.fill").font(.system(size: size*0.48)).foregroundStyle(.tint)
      }
    }
    .frame(width: size, height: size).clipShape(Circle())
    .overlay(Circle().stroke(skin.accent.opacity(0.13)))
    .task(id: revision) {
      let data = await AvatarStore.shared.read()
      if !Task.isCancelled { picture = data.flatMap { UIImage(data: $0) } }
    }
  }
}

enum ProfileRoute {
  case document(RecentFile), recovery, guide, appearance
}

struct ProfileView: View {
  let route: (ProfileRoute) -> Void
  @Environment(\.dismiss) private var dismiss
  @Environment(\.skin) private var skin
  @AppStorage("avatarRevision") private var revision = 0
  @AppStorage("profileName") private var name = ""
  @State private var item: PhotosPickerItem?
  @State private var hasPhoto = false
  @State private var failed = false
  @State private var changing = false
  @State private var storage: Payload = [:]
  func measure(_ clear: Bool = false) {
    InputRecord.queue.async {
      do {
        let result=try request(["op":"storage","clearCache":clear])
        DispatchQueue.main.async {storage=result}
      } catch {DispatchQueue.main.async {failed=true}}
    }
  }
  func amount(_ key:String)->String {
    ByteCountFormatter.string(fromByteCount:(storage[key] as? NSNumber)?.int64Value ?? 0,countStyle:.file)
  }
  @State private var clearingDrafts = false
  @State private var clearing = false
  private func setPhoto(_ item: PhotosPickerItem?) {
    changing = true
    Task {
      defer { changing = false; self.item = nil }
      do {
        let image = try await item?.loadTransferable(type: Portrait.self)
        if item != nil && image == nil { throw Problem(ui("无法打开图片")) }
        try await AvatarStore.shared.replace(with: image?.jpeg)
        revision += 1
        hasPhoto = image != nil
      } catch { failed = true }
    }
  }
  var body: some View {
    NavigationStack {
      List {
        Section {
          HStack(spacing: 18) {
            PhotosPicker(selection: $item, matching: .images, preferredItemEncoding: .current) {
              LocalAvatar(size: 72)
                .overlay(alignment: .bottomTrailing) {
                  Image(systemName:"camera.fill").font(.caption).foregroundStyle(.tint)
                    .padding(6).background(skin.surface,in:Circle())
                }
            }.buttonStyle(.plain).accessibilityLabel(ui("更换头像"))
            VStack(alignment: .leading, spacing: 6) {
              Text(name.isEmpty ? ui("我的") : name).font(.title.bold()).lineLimit(1)
              Text(ui("点击头像更换图片")).font(.footnote).foregroundStyle(.secondary)
              if hasPhoto { Button(ui("恢复默认头像")) { setPhoto(nil) }.buttonStyle(.borderless).font(.footnote) }
            }
          }.disabled(changing)
        }.listRowBackground(skin.surface)
        Section(ui("文件与记录")) {
          NavigationLink {
            ActivityHistory(start: 0, route: route)
          } label: { Label(ui("历史记录"), systemImage: "clock") }
          NavigationLink {
            ActivityHistory(start: 1, route: route)
          } label: { Label(ui("处理记录与保存路径"), systemImage: "folder") }
          Button { route(.recovery) } label: { Label(ui("恢复自动保存"),systemImage:"arrow.counterclockwise") }
        }.listRowBackground(skin.surface)
        Section {
          NavigationLink { ShortcutSettings() } label: { Label(ui("自定义常用工具"),systemImage:"square.grid.2x2") }
          NavigationLink { ProfileSettings() } label: { Label(ui("设置"), systemImage: "gearshape") }
          Button { route(.appearance) } label: { Label(ui("个性化"), systemImage: "paintpalette") }
          Button { route(.guide) } label: { Label(ui("新手教程"), systemImage: "book") }
        }.listRowBackground(skin.surface)
        Section {
          NavigationLink {
            List {
              Section {
                LabeledContent(ui("预览和识别缓存"),value:amount("cacheBytes"))
                Button(ui("清理缓存")){measure(true)}.disabled(storage["cacheBytes"] as? Int == 0)
              }
              Section {
                LabeledContent(ui("输入草稿"),value:"\(storage["drafts"] as? Int ?? 0) · "+amount("draftBytes"))
                Button(ui("清除未应用的输入草稿"),role:.destructive){clearingDrafts=true}
              }
              Section {
                LabeledContent(ui("自动恢复副本"),value:"\(storage["recoveries"] as? Int ?? 0) · "+amount("recoveryBytes"))
              } footer: {Text(ui("清理缓存保留原件与草稿。恢复副本请在主页单独管理。"))}
            }.navigationTitle(ui("本机存储")).onAppear {measure()}
          } label: {Label(ui("本机存储与草稿"),systemImage:"internaldrive")}
          Button(ui("清空全部记录"), role: .destructive) { clearing = true }
        } footer: {
          Text(ui("头像和记录仅保存在本机。可在设置中关闭记录。"))
        }.listRowBackground(skin.surface)
      }
      .scrollContentBackground(.hidden).background(skin.bg)
      .navigationBarTitleDisplayMode(.inline)
      .toolbar { Button(ui("完成")) { dismiss() } }
      .task { hasPhoto = await AvatarStore.shared.read() != nil }
      .onChange(of: item) { if let item { setPhoto(item) } }
      .clearHistoryAlert($clearing, failed: $failed) {}
      .alert(ui("删除输入草稿？不会清除历史或已应用的修改。"),isPresented:$clearingDrafts) {
        Button(ui("取消"),role:.cancel) {}
        Button(ui("删除"),role:.destructive) {
          InputRecord.queue.async {
            do { _ = try request(["op":"typing","action":"clear"]);DispatchQueue.main.async {measure()} }
            catch { DispatchQueue.main.async { failed=true } }
          }
        }
      }
      .alert(ui("操作失败，请重试"), isPresented: $failed) { Button(ui("好")) {} }
    }
  }
}

private struct ProfileSettings: View {
  @AppStorage("profileName") private var name = ""
  @AppStorage("historyDisabled") private var disabled = false
  @AppStorage("hideRecents") private var hide = false
  var body: some View {
    Form {
      LanguageSwitch()
      Section(ui("本机昵称")) {
        TextField(ui("我的"),text:$name).onChange(of:name) { name = String(name.prefix(24)) }
        Text(ui("昵称仅在这台设备显示，不会更改协作身份。")).font(.footnote).foregroundStyle(.secondary)
      }
      Section {
        Toggle(ui("记录打开和处理历史"), isOn: Binding(get: { !disabled }, set: { disabled = !$0 }))
          .accessibilityIdentifier("record-history")
        Toggle(ui("首页显示最近打开"), isOn: Binding(get: { !hide }, set: { hide = !$0 }))
      } footer: {
        Text(ui("关闭记录后，已有记录保留，不再新增文件名和保存位置。自动保存仍会保护未完成的编辑。"))
      }
      Section(ui("关于")) {
        LabeledContent("Better PDF", value: Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "")
        LabeledContent(ui("开源许可"), value: "AGPL-3.0")
      }
    }.navigationTitle(ui("设置"))
  }
}

private extension View {
  func clearHistoryAlert(_ clearing: Binding<Bool>, failed: Binding<Bool>,
                         completion: @escaping () -> Void) -> some View {
    alert(ui("清空全部记录？"), isPresented: clearing) {
      Button(ui("取消"), role: .cancel) {}
      Button(ui("清空"), role: .destructive) {
        Task {
          do { try await RecentFiles.shared.clearHistory(); completion() }
          catch { failed.wrappedValue = true }
        }
      }
    } message: {
      Text(ui("移除打开记录、处理记录和保存路径。原文件、导出文件、自动保存副本和头像都会保留。"))
    }
  }
}

private struct ActivityHistory: View {
  @State private var tab: Int
  @State private var files: [RecentFile] = []
  @State private var outputs: [ProcessedFile] = []
  @State private var clearing = false
  @State private var failed = false
  let route: (ProfileRoute) -> Void
  init(start: Int, route: @escaping (ProfileRoute) -> Void) {
    _tab = State(initialValue: start)
    self.route = route
  }
  var body: some View {
    VStack(spacing: 0) {
      Picker(ui("记录类型"),selection: $tab) {
        Text(ui("最近打开")).tag(0)
        Text(ui("处理记录")).tag(1)
      }.pickerStyle(.segmented).padding()
      if tab == 0 && files.isEmpty || tab == 1 && outputs.isEmpty {
        ContentUnavailableView(tab == 0 ? ui("暂无打开记录") : ui("暂无处理记录"), systemImage: "clock")
      } else {
        List {
          if tab == 0 {
            ForEach(files) { file in
              Button { route(.document(file)) } label: {
                VStack(alignment:.leading,spacing:6) {
                  Text(file.name).foregroundStyle(.primary)
                  Text(file.opened,format:.dateTime.month().day().hour().minute()).font(.caption).foregroundStyle(.secondary)
                }
              }.swipeActions {
                Button(ui("移除"),role:.destructive) {
                  Task {
                    do { files = try await RecentFiles.shared.remove(file.id) }
                    catch { failed = true }
                  }
                }
              }
            }
          } else {
            ForEach(outputs) { row in
              VStack(alignment:.leading,spacing:7) {
                HStack {
                  Text(row.operation).font(.headline)
                  Spacer()
                  Text(row.date,format:.dateTime.month().day().hour().minute()).font(.caption)
                }
                Text(row.source).font(.subheadline)
                if let location = row.location {
                  Label(ui("已保存"),systemImage:"checkmark.circle").foregroundStyle(.green)
                  Text(location).font(.footnote).textSelection(.enabled)
                } else {
                  Text(row.output).font(.footnote)
                  Text(ui("已生成 · 未确认保存位置")).font(.footnote).foregroundStyle(.secondary)
                }
              }.padding(.vertical,4)
            }
          }
        }.listStyle(.plain)
      }
    }
    .navigationTitle(ui("历史记录")).navigationBarTitleDisplayMode(.inline)
    .toolbar {
      if !files.isEmpty || !outputs.isEmpty {
        Button(ui("清空全部")) { clearing = true }
      }
    }
    .task {
      files = await RecentFiles.shared.read()
      outputs = await RecentFiles.shared.outputs()
    }
    .clearHistoryAlert($clearing, failed: $failed) { files = []; outputs = [] }
    .alert(ui("无法移除记录，请重试"),isPresented: $failed) { Button(ui("好")) {} }
  }
}

private struct ShortcutSettings: View {
  @AppStorage("quickTools") private var shortcuts = ""
  @State private var slot = 0
  var body: some View {
    let current = Tool.shortcuts(shortcuts)
    List {
      Section(ui("选择首页要更换的位置")) {
        ForEach(current.indices,id: \.self) { index in
          Button { slot = index } label: {
            HStack {
              Text(String(index + 1)).foregroundStyle(.secondary)
              Text(current[index].title)
              Spacer()
              if slot == index { Image(systemName:"checkmark") }
            }
          }
        }
        Button(ui("恢复默认排列")) { shortcuts = "" }
      }
      ForEach(SectionKind.allCases,id: \.self) { group in
        Section(group.rawValue) {
          ForEach(Tool.byGroup[group] ?? []) { tool in
            Button {
              var ids = current.map(\.id)
              if let previous = ids.firstIndex(of: tool.id) { ids.swapAt(slot, previous) }
              else { ids[slot] = tool.id }
              shortcuts = ids.joined(separator:",")
            } label: {
              HStack {
                Label(tool.title,systemImage:tool.icon).foregroundStyle(group.tint)
                Spacer()
                if let i = current.firstIndex(of: tool) { Text(String(i+1)).foregroundStyle(.secondary) }
              }
            }
          }
        }
      }
    }.navigationTitle(ui("常用工具"))
  }
}
