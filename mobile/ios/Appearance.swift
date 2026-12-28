// SPDX-License-Identifier: AGPL-3.0-only
import SwiftUI
import ImageIO

func resource<T: Decodable>(_ name: String) -> T? {
  guard let file = Bundle.main.url(forResource: name, withExtension: "json"),
    let data = try? Data(contentsOf: file) else { return nil }
  return try? JSONDecoder().decode(T.self, from: data)
}

enum HomePanel: String, Identifiable {
  case appearance, guide, profile
  var id: String { rawValue }
}

struct Palette: Decodable, Identifiable {
  let id, zh, bg, surface, accent: String
  let dark: Bool
  let scene: Bool?
  static let all: [Palette] = resource("themes") ?? []
  static let basic = Palette(id:"light",zh:"白",bg:"f6f8fc",surface:"ffffff",accent:"285bc7",dark:false,scene:nil)
  static func color(_ hex: String) -> Color {
    let n = Int(hex,radix:16) ?? 0
    return Color(red: Double(n>>16)/255, green:Double(n>>8 & 255)/255, blue:Double(n & 255)/255)
  }
}

struct Skin {
  let palette: Palette
  let night: Bool
  let tone: String
  var dark: Bool { palette.dark || (palette.scene == true && night) }
  var colors: Palette { dark && !palette.dark ? Palette.all.first{$0.id=="dark"} ?? palette : palette }
  var surface: Color { Palette.color(colors.surface) }
  var bg: Color { Palette.color(colors.bg) }
  var accent: Color {
    let values=["blue":["255ac9","95b9ff"],"jade":["00675b","69dfc9"],"iris":["6741bc","c8acff"],"rose":["aa315e","ffacd0"]]
    return Palette.color(values[tone]?[dark ? 1:0] ?? colors.accent)
  }
}
extension EnvironmentValues {
  @Entry var skin = Skin(palette:.basic,night:false,tone:"auto")
}

struct ThemedReader: View {
  @AppStorage("themeID") var choice = "system"
  @AppStorage("lightCycle") var lighting = "auto"
  @AppStorage("accentID") var accent = "auto"
  @Environment(\.colorScheme) var system
  @Environment(\.accessibilityReduceMotion) var reduce
  var body: some View {
    TimelineView(.everyMinute) { time in
      let hour = Calendar.current.component(.hour,from:time.date)
      let night = lighting == "night" || (lighting == "auto" && !(6..<18).contains(hour))
      let id = choice == "system" ? (system == .dark ? "dark" : "light") : choice
      let skin = Skin(palette:Palette.all.first{$0.id==id} ?? .basic,night:night,tone:accent)
      Reader().environment(\.skin,skin)
        .preferredColorScheme(choice == "system" ? nil : (skin.dark ? .dark : .light))
        .tint(skin.accent)
        .animation(reduce ? nil:.easeOut(duration:0.16), value:id)
    }
  }
}

// Decode only the requested size, off the main thread. Preview tiles never retain a full wallpaper.
struct Wallpaper: View {
  let id: String
  let night: Bool
  var preview = false
  @State private var picture: UIImage?
  private var key: String { id + (night ? "-night" : "-day") }
  var body: some View {
    GeometryReader { frame in
      if let picture {
        Image(uiImage:picture).resizable().scaledToFill()
          .frame(width:frame.size.width,height:frame.size.height).clipped()
      }
    }.accessibilityHidden(true).allowsHitTesting(false)
      .task(id:key) {
        let name = key, limit = preview ? 320 : 1600
        let result = await Task.detached(priority:.utility) { () -> UIImage? in
          guard let url = Bundle.main.url(forResource:name, withExtension:"jpg",subdirectory:"themes"),
            let source = CGImageSourceCreateWithURL(url as CFURL,nil),
            let image = CGImageSourceCreateThumbnailAtIndex(source,0,[
              kCGImageSourceCreateThumbnailFromImageAlways:true,
              kCGImageSourceShouldCacheImmediately:true,
              kCGImageSourceThumbnailMaxPixelSize:limit
            ] as CFDictionary) else { return nil }
          return UIImage(cgImage:image)
        }.value
        if !Task.isCancelled { picture=result }
      }
  }
}
struct ScenicBackdrop: View {
  @Environment(\.skin) var skin
  var body: some View {
    ZStack {
      skin.bg
      if skin.palette.scene == true { Wallpaper(id:skin.palette.id,night:skin.night).opacity(0.21) }
    }.ignoresSafeArea()
  }
}
struct ScenicHero: View {
  @Environment(\.skin) var skin
  var body: some View {
    ZStack {
      skin.accent
      if skin.palette.scene == true { Wallpaper(id:skin.palette.id,night:skin.night) }
      LinearGradient(colors:[.black.opacity(skin.palette.scene == true || skin.dark ? 0.70 : 0.24),
                             .black.opacity(skin.dark ? 0.28:0.06)],startPoint:.leading,endPoint:.trailing)
    }
  }
}
struct AppearancePanel: View {
  @AppStorage("themeID") var choice = "system"
  @AppStorage("lightCycle") var lighting = "auto"
  @AppStorage("accentID") var accent = "auto"
  @Environment(\.skin) var skin
  @Environment(\.dismiss) var dismiss
  var body: some View {
    NavigationStack {
      ScrollView {
        VStack(spacing:20) {
          Button { choice="system" } label: {
            Label(ui("跟随系统"),systemImage:choice=="system" ? "checkmark.circle.fill":"circle")
              .frame(maxWidth:.infinity,alignment:.leading).padding().background(skin.surface,in:.rect(cornerRadius:16))
          }
          LazyVGrid(columns:[GridItem(.adaptive(minimum:135),spacing:14)],spacing:18) {
            ForEach(Palette.all) { item in
              Button { choice=item.id } label: {
                VStack {
                  ZStack {
                    Palette.color(item.bg)
                    if item.scene == true { Wallpaper(id:item.id,night:skin.night,preview:true) }
                    else { Text("Aa").font(.title.bold()).foregroundStyle(item.dark ? Color.white : Color.black) }
                  }.frame(height:92).clipShape(.rect(cornerRadius:15))
                    .overlay(RoundedRectangle(cornerRadius:15).stroke(choice==item.id ? skin.accent : Color.secondary.opacity(0.2),lineWidth:choice==item.id ? 3:1))
                  HStack { Text(ui(item.zh)); if choice==item.id {Image(systemName:"checkmark.circle.fill").foregroundStyle(.tint)} }
                }
              }.buttonStyle(.plain).accessibilityAddTraits(choice==item.id ? .isSelected:[])
            }
          }
          VStack {
            Picker(ui("风景光线"),selection:$lighting) { Text(ui("随时间")).tag("auto");Text(ui("日景")).tag("day");Text(ui("夜景")).tag("night") }.pickerStyle(.segmented)
            LabeledContent(ui("强调色")) {
              Picker(ui("强调色"),selection:$accent) {
                Text(ui("跟随主题")).tag("auto");Text(ui("蓝色")).tag("blue");Text(ui("青绿")).tag("jade");Text(ui("紫罗兰")).tag("iris");Text(ui("玫瑰")).tag("rose")
              }.labelsHidden()
            }
            Text(ui("自动模式使用当地时间，早 6 点切换到日景，晚 6 点切换到夜景。")).font(.footnote).foregroundStyle(.secondary)
          }.padding().background(skin.surface,in:.rect(cornerRadius:16))
        }.padding()
      }.background(skin.bg).navigationTitle(ui("个性化主题")).navigationBarTitleDisplayMode(.inline)
        .toolbar { Button(ui("完成")){dismiss()} }
    }
  }
}
struct TourPanel: View {
  let finish: () -> Void
  @State private var step=0
  @Environment(\.skin) var skin
  @Environment(\.accessibilityReduceMotion) var reduce
  private let cards=[
    ("folder",ui("打开第一份文档"),ui("点「打开文档」选择本机 PDF、Word、Excel 或 PPT。PDF 可双指缩放、左右翻页。")),
    ("magnifyingglass",ui("搜索你要做的事"),ui("试试「减小体积」「去水印」或「扫描件」。选好工具和文件，核对页面及参数。")),
    ("square.and.arrow.up",ui("保存可带走的副本"),ui("点「导出副本」，再选择「存储到文件」。首页可重看教程，也可以换主题。"))]
  var body: some View {
    VStack {
      HStack { Text("Better PDF").font(.headline);Spacer();Button(ui("跳过"),action:finish) }
      LanguageSwitch()
      TabView(selection:$step) {
        ForEach(cards.indices,id:\.self) { index in
          ScrollView {
            VStack(alignment:.leading,spacing:18){
              Image(systemName:cards[index].0).font(.system(size:56,weight:.medium))
                .foregroundStyle(.tint).frame(maxWidth:.infinity,minHeight:170)
                .background(skin.accent.opacity(0.10),in:.rect(cornerRadius:26))
              Text(cards[index].1).font(.title.bold())
              Text(cards[index].2).font(.body).foregroundStyle(.secondary).lineSpacing(5)
            }.padding(.vertical,24).padding(.horizontal,2)
          }.tag(index)
        }
      }.tabViewStyle(.page(indexDisplayMode:.never))
      HStack {
        if step>0 { Button(ui("上一步")){withAnimation(reduce ? nil:.easeOut(duration:0.18)){step-=1}} }
        Spacer()
        Text("\(step+1) / 3").monospacedDigit().foregroundStyle(.secondary)
        Spacer()
        Button(step==2 ? ui("开始使用"):ui("下一步")) {
          if step==2 { finish() } else { withAnimation(reduce ? nil:.easeOut(duration:0.18)){step+=1} }
        }.buttonStyle(.borderedProminent).controlSize(.large).foregroundStyle(skin.dark ? Color.black:Color.white)
      }
    }.padding(24).background(skin.surface)
  }
}
