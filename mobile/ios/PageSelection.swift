// SPDX-License-Identifier: AGPL-3.0-only
import SwiftUI

struct PageSelection: View {
  let document: Payload
  let count: Int
  let export: (String, [Int], String) -> Void
  @Environment(\.dismiss) private var dismiss
  @State private var start: Int
  @State private var selection: [Int]
  @State private var images: [UIImage?] = []
  @State private var failed = false

  init(document: Payload, page: Int, count: Int, export: @escaping (String,[Int],String) -> Void) {
    self.document = document
    self.count = count
    self.export = export
    _start = State(initialValue: page / 12 * 12)
    _selection = State(initialValue: [page + 1])
  }

  var body: some View {
    NavigationStack {
      VStack {
        HStack {
          Button(ui("上一组")) { start -= 12 }.disabled(start == 0)
          Spacer()
          Text("\(start+1)–\(min(count,start+12)) / \(count)").monospacedDigit()
          Spacer()
          Button(ui("下一组")) { start += 12 }.disabled(start + 12 >= count)
        }
        if failed { Text(ui("预览不可用，仍可按页码选择")).font(.caption) }
        ScrollView {
          LazyVGrid(columns: [GridItem(.adaptive(minimum: 88))],spacing: 12) {
            ForEach(start..<min(count, start + 12), id: \.self) { i in
              let index = selection.firstIndex(of: i+1)
              Button {
                if let index { selection.remove(at:index) } else { selection.append(i+1) }
              } label: {
                VStack {
                  ZStack(alignment:.topTrailing) {
                    RoundedRectangle(cornerRadius: 8).fill(.quaternary)
                    if i-start < images.count, let image = images[i-start] {
                      Image(uiImage:image).resizable().scaledToFit().frame(maxWidth:.infinity,maxHeight:.infinity)
                    }
                    if let index {
                      Text("\(index+1)").font(.caption.bold()).padding(6).foregroundStyle(.white)
                        .background(Color.accentColor,in:Circle())
                    }
                  }.frame(height:115)
                  Text((inEnglish ? "Page \(i+1)" : "第 \(i+1) 页")).font(.caption)
                }.padding(4).background(Color.accentColor.opacity(index == nil ? 0 : 0.16),in:RoundedRectangle(cornerRadius:10))
              }.accessibilityAddTraits(index == nil ? [] : .isSelected)
            }
          }
        }
        Text(ui("按选择顺序提取或导出，原文件保持不变")).font(.caption).foregroundStyle(.secondary)
        HStack {
          Button(ui("全选")) { selection = Array(1...count) }
          Button(ui("清空")) { selection.removeAll() }
          Spacer()
          Menu((inEnglish ? "Process \(selection.count) pages" : "处理 \(selection.count) 页")) {
            Button(ui("提取为 PDF")) { export("batch_extract",selection,ui("提取页面")) }
            Button(ui("导出图片 ZIP")) { export("batch_images",selection,ui("导出图片")) }
            Button(ui("顺时针旋转 90°")) { export("batch_rotate",selection,ui("旋转页面")) }
            Button(ui("删除选中页"),role:.destructive) { export("batch_delete",selection,ui("删除页面")) }
              .disabled(selection.count == count)
          }.buttonStyle(.borderedProminent).disabled(selection.isEmpty)
        }.controlSize(.large)
      }.padding().navigationTitle(ui("选择页面")).navigationBarTitleDisplayMode(.inline)
        .toolbar { Button(ui("取消")) { dismiss() } }
        .task(id:start) {
          images = []
          failed = false
          let cmd = next(document,"page_grid",["page":start])
          do {
            let result = try await Task.detached { try request(cmd) }.value
            guard !Task.isCancelled else { return }
            images = (result["images"] as? [String] ?? []).map {
              guard let data = Data(base64Encoded:$0) else { return nil }
              return UIImage(data:data)
            }
            failed = images.contains { $0 == nil }
          } catch { if !Task.isCancelled { failed = true } }
        }
    }
  }
}

struct PageComparison: View {
  let paths: [String]
  @State private var side = 1
  @State private var factor = 1.5
  @State private var images: [UIImage] = []
  var body: some View {
    VStack {
      Picker(ui("画质对比"),selection:$side) {
        Text(ui("原件")).tag(0)
        Text(ui("压缩后")).tag(1)
      }.pickerStyle(.segmented)
      if images.count == 2 {
        GeometryReader { geo in
          ScrollView([.horizontal,.vertical]) {
            Image(uiImage:images[side]).resizable().scaledToFit().frame(width:geo.size.width*factor)
          }
        }.frame(height:240)
        HStack {
          Image(systemName:"minus.magnifyingglass")
          Slider(value:$factor,in:1...5)
          Image(systemName:"plus.magnifyingglass")
        }
      }
    }.task(id:paths) { images = paths.compactMap { UIImage(contentsOfFile:$0) } }
  }
}

struct ConversionReview: View {
  let items:[Payload]
  let document:Payload
  @State private var index=0
  @State private var image:UIImage?
  @State private var expanded=false
  var body:some View {
    DisclosureGroup(items.first?["office"] as? Bool == true ? ui("核对输出首页") : (inEnglish ? "Review · \(items.count)" : "核对问题页 · \(items.count)"), isExpanded:$expanded) {
      if expanded {
        let item=items[index]
        VStack(alignment:.leading, spacing:10){
          Picker(ui("选择问题页"),selection:$index){
            ForEach(items.indices,id:\.self){ n in
              Text((inEnglish ? "Page \(items[n]["page"] as? Int ?? 0)" : "第 \(items[n]["page"] as? Int ?? 0) 页")).tag(n)
            }
          }
          Text(ui(item["reason"] as? String ?? "")).font(.footnote)
          if let image { Image(uiImage:image).resizable().scaledToFit() }
          ForEach(["source","output"],id:\.self){ key in
            Text(key=="source" ? ui("原页提取内容"):ui("导出文件回读")).font(.headline)
            let text=item[key] as? String ?? ""
            Text(text.isEmpty ? ui("没有对应文字"):text).font(.footnote).textSelection(.enabled)
          }
          Text(ui("最多显示 1,000 字，请在 Office 中核对最终排版。")).font(.caption).foregroundStyle(.secondary)
        }.task(id:index){
          image=nil
          if item["office"] as? Bool == true {
            if let path=item["preview"] as? String { image=UIImage(contentsOfFile:path) }
            return
          }
          let cmd=next(document,"render",["page":(item["page"] as? Int ?? 1)-1])
          let result=try? await Task.detached { try request(cmd) }.value
          if !Task.isCancelled,let path=result?["path"] as? String { image=UIImage(contentsOfFile:path) }
        }
      }
    }
  }
}
