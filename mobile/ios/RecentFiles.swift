// SPDX-License-Identifier: AGPL-3.0-only
import CryptoKit
import SwiftUI

struct RecentFile: Codable, Identifiable, Sendable {
  let id: String
  let name: String
  let opened: Date
  let bookmark: Data?

  // Called while the picker's access grant is still active. A provider may
  // allow one-time access only. Keep the name so the user can select it again.
  init(url: URL) {
    id = Data(SHA256.hash(data: Data(url.standardizedFileURL.path.utf8))).base64EncodedString()
    name = url.lastPathComponent
    opened = Date()
    bookmark = try? url.bookmarkData(options: .minimalBookmark, includingResourceValuesForKeys: nil,
                                      relativeTo: nil)
  }

  func resolve() throws -> URL {
    var stale = false
    guard let bookmark,
      let url = try? URL(resolvingBookmarkData: bookmark, options: .withoutUI, relativeTo: nil,
                         bookmarkDataIsStale: &stale), url.isFileURL else {
      throw Problem(ui("文件已移动或访问权限已过期，请重新选择文件。"))
    }
    // A successful open always replaces the bookmark, including stale ones.
    return url
  }
}

struct ProcessedFile: Codable, Identifiable, Sendable {
  let id: UUID
  let source, operation, output: String
  let date: Date
  var location: String?

  static func label(for kind: String) -> String {
    switch kind {
    case "office_pdf": return ui("转 PDF")
    case "odd": return ui("提取奇数页")
    case "even": return ui("提取偶数页")
    case "duplex": return ui("交错合并")
    case "reverse": return ui("逆序排列")
    default: return Tool.all.first(where: { $0.id == kind })?.title ?? ui("导出副本")
    }
  }
}

actor RecentFiles {
  static let shared = RecentFiles()

  private func location(_ filename: String = "index.json") throws -> URL {
    var name = "RecentFiles"
    #if targetEnvironment(simulator) && DEBUG
      if ProcessInfo.processInfo.environment["BPDF_UI_FIXTURE"] == "1" {
        name = "FixtureHistory"
        // Test data survives a relaunch within a test, never across suites.
        if let id=ProcessInfo.processInfo.environment["BPDF_UI_HISTORY"], let uuid=UUID(uuidString:id) {
          name += "-"+uuid.uuidString
        }
      }
    #endif
    var folder = URL.applicationSupportDirectory.appending(path: name, directoryHint: .isDirectory)
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    var flags = URLResourceValues()
    flags.isExcludedFromBackup = true
    try folder.setResourceValues(flags)
    return folder.appending(path: filename)
  }

  func read() -> [RecentFile] {
    guard let url = try? location(), let data = try? Data(contentsOf: url),
          let rows = try? JSONDecoder().decode([RecentFile].self, from: data) else { return [] }
    return Array(rows.prefix(12))
  }

  private func write(_ rows: [RecentFile]) throws {
    let url = try location()
    if rows.isEmpty {
      if FileManager.default.fileExists(atPath: url.path) { try FileManager.default.removeItem(at: url) }
    } else {
      try JSONEncoder().encode(rows).write(to: url, options: [.atomic, .completeFileProtection])
    }
  }

  func remember(_ file: RecentFile, replacing previous: String?) throws {
    guard Self.enabled else { return }
    let older = read().filter { $0.id != file.id && $0.id != previous }
    try write([file] + older.prefix(11))
  }

  static var enabled: Bool { !UserDefaults.standard.bool(forKey: "historyDisabled") }

  func outputs() -> [ProcessedFile] {
    guard let file = try? location("outputs.json"), let data = try? Data(contentsOf: file),
          let list = try? JSONDecoder().decode([ProcessedFile].self, from: data) else { return [] }
    return Array(list.prefix(50))
  }

  private func writeOutputs(_ rows: [ProcessedFile]) throws {
    let file = try location("outputs.json")
    if rows.isEmpty {
      if FileManager.default.fileExists(atPath: file.path) { try FileManager.default.removeItem(at: file) }
    } else {
      try JSONEncoder().encode(Array(rows.prefix(50))).write(to: file, options: [.atomic, .completeFileProtection])
    }
  }

  func record(_ output: ProcessedFile) throws {
    guard Self.enabled else { return }
    try writeOutputs([output] + outputs())
  }

  func saved(_ id: UUID, at url: URL) throws {
    guard Self.enabled else { return }
    var rows = outputs()
    guard let index = rows.firstIndex(where: { $0.id == id }) else { return }
    let path = url.path(percentEncoded: false)
    if !url.isFileURL || path.isEmpty {
      rows[index].location = ui("系统未提供位置")
    } else if let range = path.range(of: "/com~apple~CloudDocs/") {
      rows[index].location = "iCloud Drive/" + path[range.upperBound...]
    } else if let range = path.range(of: "/File Provider Storage/") {
      rows[index].location = "文件/" + path[range.upperBound...]
    } else {
      rows[index].location = path.contains("/Containers/") || path.contains("/var/mobile/") ?
        url.lastPathComponent + ui(" · 系统未提供公开路径") : path
    }
    try writeOutputs(rows)
  }

  func clearHistory() throws {
    try write([])
    try writeOutputs([])
  }

  func remove(_ id: String?) throws -> [RecentFile] {
    let remaining = id == nil ? [] : read().filter { $0.id != id }
    try write(remaining)
    return remaining
  }
}

struct RecentSection: View {
  let reopen: (RecentFile) -> Void
  @Environment(\.skin) private var skin
  @State private var files: [RecentFile] = []
  @State private var clearing = false
  @State private var failed = false
  @State private var expanded = false

  private func remove(_ id: String?) {
    Task {
      do { files = try await RecentFiles.shared.remove(id) }
      catch { failed = true }
    }
  }

  var body: some View {
    VStack(spacing: 8) {
      if !files.isEmpty {
        HStack {
          Text(ui("最近打开")).font(.title3.bold())
          Spacer()
          Button(ui("清空记录")) { clearing = true }.foregroundStyle(.tint).frame(minHeight: 44)
        }
        VStack(spacing: 0) {
          ForEach(files.prefix(expanded ? 12 : 3)) { file in
            HStack(spacing: 0) {
              Button { reopen(file) } label: {
                HStack(spacing: 12) {
                  Image(systemName: "doc.text").foregroundStyle(.tint)
                  VStack(alignment: .leading, spacing: 3) {
                    Text(file.name).lineLimit(1).truncationMode(.middle)
                    Text(file.opened, format: .dateTime.month().day().hour().minute())
                      .font(.caption).foregroundStyle(.secondary)
                  }
                  Spacer(minLength: 4)
                }.frame(minHeight: 58).contentShape(Rectangle())
              }.accessibilityIdentifier("recent-open")
              Button { remove(file.id) } label: {
                Image(systemName: "xmark").font(.footnote).foregroundStyle(.secondary)
                  .frame(width: 44, height: 44).contentShape(Rectangle())
              }.accessibilityLabel(ui("从最近打开移除 ") + file.name).accessibilityIdentifier("recent-remove")
            }.padding(.leading, 16)
            if file.id != files.prefix(expanded ? 12 : 3).last?.id { Divider().padding(.leading, 46) }
          }
          if files.count > 3 {
            Button(expanded ? ui("收起") : (inEnglish ? "See all (\(files.count))" : "查看全部（\(files.count)）")) { expanded.toggle() }
              .foregroundStyle(.tint).frame(minHeight: 44)
          }
        }.background(skin.surface, in: .rect(cornerRadius: 18))
      }
    }
    .task { files = await RecentFiles.shared.read() }
    .alert(ui("清空最近打开？"), isPresented: $clearing) {
      Button(ui("取消"), role: .cancel) {}
      Button(ui("清空"), role: .destructive) { remove(nil) }
    } message: { Text(ui("只移除本机的打开记录，原文件和自动保存的副本都会保留。")) }
    .alert(ui("无法移除记录，请重试"), isPresented: $failed) { Button(ui("好")) {} }
  }
}
