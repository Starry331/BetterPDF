// SPDX-License-Identifier: AGPL-3.0-only
import SwiftUI

// Keystrokes stay outside the document view. Serialize writes, including the
// final removal after a successful apply, so a delayed save cannot resurrect it.
final class InputRecord: ObservableObject, @unchecked Sendable {
  static let queue = DispatchQueue(label:"org.bpdf.typing",qos:.utility)
  private let fields: Payload
  private var token: String?
  private var pending: DispatchWorkItem?
  private var generation = 0
  @Published var status = ""
  @Published var saved: String?
  @Published var changed = false
  @Published var loading = true
  init(_ args: Payload) {
    fields = args
    guard !args.isEmpty else { loading=false; status=ui("本次输入不暂存");return }
    Self.queue.async {
      do {
        let result = try self.send("load")
        DispatchQueue.main.async {
          self.saved = result["text"] as? String
          self.changed = result["changed"] as? Bool == true
          self.loading = false
        }
      } catch { DispatchQueue.main.async { self.status=ui("草稿读取失败"); self.loading=false } }
    }
  }
  private func send(_ action:String,_ text:String? = nil) throws -> Payload {
    var q = fields
    q["op"]="typing"; q["action"]=action; q["token"]=token; q["text"]=text
    let r = try request(q)
    token = r["token"] as? String
    return r
  }
  func store(_ text:String?, immediate:Bool=false) {
    guard !fields.isEmpty else {return}
    pending?.cancel()
    generation += 1
    let version = generation
    status = text == nil ? "" : ui("输入中…")
    let job = DispatchWorkItem { [self] in
      let ok = (try? send(text == nil ? "drop":"save",text)) != nil
      DispatchQueue.main.async { [self] in
        guard version == generation else {return}
        pending = nil
        status = ok ? (text == nil ? "" : ui("草稿已保存到本机")) : ui("草稿写入失败，请勿关闭")
      }
    }
    pending = job
    Self.queue.asyncAfter(deadline:.now() + (immediate || text == nil ? 0:0.26),execute:job)
  }
}

struct QuickInput: View {
  let label: String
  let initial: String
  @State private var text: String
  @StateObject private var record: InputRecord
  let singleLine: Bool
  let canAdvance: Bool
  let more: ((String) -> Void)?
  let cancel: () -> Void
  let submit: (String,Bool,@escaping () -> Void) -> Void
  @Environment(\.scenePhase) private var phase
  init(label:String,initial:String,singleLine:Bool,fields:Payload,canAdvance:Bool,
       more:((String)->Void)?,cancel:@escaping ()->Void,
       submit:@escaping (String,Bool,@escaping ()->Void)->Void) {
    self.label=label;self.initial=initial;self.singleLine=singleLine
    self.more=more;self.cancel=cancel;self.submit=submit;self.canAdvance=canAdvance
    _text=State(initialValue:initial)
    _record=StateObject(wrappedValue:InputRecord(fields))
  }
  @FocusState private var focused: Bool
  private func apply(_ advance:Bool) {
    submit(text,advance) { [record] in record.store(nil) }
  }
  var body: some View {
    VStack(spacing:2) {
      if let saved=record.saved {
        Text(record.changed ? ui("原文或修订有变化，请核对后再应用") : ui("上次未应用的输入")).font(.caption.bold())
        ScrollView {
          Text(ui("原文  ")+initial+ui("\n草稿  ")+saved).font(.footnote).frame(maxWidth:.infinity,alignment:.leading)
        }.frame(maxHeight:95)
        HStack {
          Button(ui("放弃草稿"),role:.destructive) {record.saved=nil;record.store(nil);focused=true}
          Spacer()
          Button(ui("恢复到输入框")) {text=saved;record.saved=nil;focused=true}
        }
      } else if !record.status.isEmpty { Text(record.status).font(.caption).foregroundStyle(.secondary) }
      HStack(alignment:.bottom,spacing:6) {
        Button(ui("取消"),systemImage:"xmark") {
          if record.saved == nil {record.store(nil)}
          cancel()
        }.labelStyle(.iconOnly).frame(width:34,height:44)
        Group {
          TextField(label,text:$text,axis:singleLine ? .horizontal : .vertical).lineLimit(1...5)
            .focused($focused).textFieldStyle(.roundedBorder).padding(.vertical,5)
            .accessibilityIdentifier("quick-input")
          if let more {
            Button(ui("更多格式"),systemImage:"textformat",action:{more(text)}).labelStyle(.iconOnly).frame(minWidth:34,minHeight:44)
          }
          if canAdvance {
            Button(ui("应用并编辑下一项"),systemImage:"arrow.right") { apply(true) }.keyboardShortcut(.return,modifiers:.command)
              .accessibilityIdentifier("quick-next").labelStyle(.iconOnly).frame(width:34,height:44)
          }
          Button(ui("应用"),systemImage:"checkmark") {apply(false)}
            .accessibilityIdentifier("quick-apply").labelStyle(.iconOnly).buttonStyle(.borderedProminent)
            .frame(minHeight:44).disabled((more == nil || singleLine) && text.trimmingCharacters(in:.whitespacesAndNewlines).isEmpty)
        }.disabled(record.loading || record.saved != nil)
      }
    }.padding(.horizontal,10).padding(.vertical,5).background(.bar)
      .onChange(of:record.loading,initial:true){ _,loading in focused = !loading && record.saved == nil }
      .onChange(of:text){ _,new in record.store(new == initial ? nil:new) }
      .onChange(of:phase){ _,state in
        if state != .active && text != initial && record.saved == nil {record.store(text,immediate:true)}
      }
  }
}
