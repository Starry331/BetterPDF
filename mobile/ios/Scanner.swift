// SPDX-License-Identifier: AGPL-3.0-only
import SwiftUI
import PhotosUI
import VisionKit

private struct Paper: Identifiable {
  let id = UUID()
  let original: URL
  var filter = 1
  var turns = 0
  var auto = true
  var corners: [Double]?
  var detected: [Double]?
  func render(_ preview: Bool, _ token: String) throws -> (URL,[Double]?) {
    let target = original.deletingLastPathComponent().appending(path:preview ? "preview.jpg":"final.jpg")
    var body:Payload = ["op":"scan_page","source":original.path,"dest":target.path,
                        "filter":filter,"turns":turns,"auto":auto,"requestId":token]
    if let corners { body["corners"] = corners }
    let response = try request(body)
    return (target, response["cropped"] as? Bool == true ? response["corners"] as? [Double] : nil)
  }

  static func store(_ data: Data, in folder: URL, camera: Bool) throws -> Paper {
    guard data.count <= 64<<20,let source = CGImageSourceCreateWithData(data as CFData,nil),
          let image = CGImageSourceCreateThumbnailAtIndex(source,0,[
            kCGImageSourceCreateThumbnailFromImageAlways:true,kCGImageSourceThumbnailMaxPixelSize:3508,
            kCGImageSourceCreateThumbnailWithTransform:true] as CFDictionary) else { throw Problem(ui("照片无法读取")) }
    let dir = folder.appending(path:UUID().uuidString)
    try FileManager.default.createDirectory(at:dir,withIntermediateDirectories:true)
    let file = dir.appending(path:"source.jpg")
    let format = UIGraphicsImageRendererFormat()
    format.scale = 1
    format.opaque = true
    format.preferredRange = .standard
    let rect = CGRect(x:0,y:0,width:image.width,height:image.height)
    let jpeg = UIGraphicsImageRenderer(size:rect.size,format:format).jpegData(withCompressionQuality:0.975) { ctx in
      UIColor.white.setFill(); ctx.fill(rect)
      UIImage(cgImage:image).draw(in:rect)
    }
    try jpeg.write(to:file,options:[.atomic,.completeFileProtection])
    // VisionKit already corrected perspective. Never crop that page a second time by default.
    return Paper(original:file,auto:!camera)
  }
}

private struct DocumentCamera: UIViewControllerRepresentable {
  var finish:(VNDocumentCameraScan?,String?)->Void
  class Delegate:NSObject,VNDocumentCameraViewControllerDelegate {
    let owner:DocumentCamera
    init(_ owner:DocumentCamera){self.owner=owner}
    func documentCameraViewControllerDidCancel(_ controller:VNDocumentCameraViewController){owner.finish(nil,nil)}
    func documentCameraViewController(_ controller:VNDocumentCameraViewController,didFinishWith scan:VNDocumentCameraScan){owner.finish(scan,nil)}
    func documentCameraViewController(_ controller:VNDocumentCameraViewController,didFailWithError error:Error){owner.finish(nil,ui("无法拍摄，请检查相机权限或从照片导入。"))}
  }
  func makeCoordinator()->Delegate {Delegate(self)}
  func makeUIViewController(context:Context)->VNDocumentCameraViewController{
    let vc=VNDocumentCameraViewController()
    vc.delegate=context.coordinator
    return vc
  }
  func updateUIViewController(_ controller:VNDocumentCameraViewController,context:Context){}
}

struct ScanStudio:View {
  let finish:(Payload)->Void
  @Environment(\.dismiss) private var dismiss
  @State private var folder=FileManager.default.temporaryDirectory.appending(path:"scan-"+UUID().uuidString)
  @State private var pages=[Paper]()
  @State private var index=0
  @State private var picks=[PhotosPickerItem]()
  @State private var camera=false
  @State private var image:UIImage?
  @State private var busy=""
  @State private var token=""
  @State private var cancelled=false
  @State private var error=""
  @State private var crop=false
  @State private var discard=false
  @State private var points=[0.0,0,1,0,1,1,0,1]
  private let filters=[ui("原色"),ui("增强"),ui("灰度"),ui("票据"),ui("黑白")]
  private func work(_ message:String,_ perform:@escaping (String)async throws->Void){
    guard busy.isEmpty else{return}
    busy=message;cancelled=false;token=UUID().uuidString
    Task { @MainActor in
      defer{busy=""}
      do {try await perform(token)}
      catch {if !cancelled{self.error=error.localizedDescription}}
    }
  }
  private func refresh(_ id:String)async throws{
    let page=pages[index]
    image=nil
    let result=try await Task.detached(priority:.userInitiated){try page.render(true,id)}.value
    image=UIImage(contentsOfFile:result.0.path)
    pages[index].detected=result.1
  }
  private func preview(){work(ui("正在处理")){id in try await refresh(id)}}
  private func add(_ items:[PhotosPickerItem],_ scan:VNDocumentCameraScan?=nil){
    let count=scan?.pageCount ?? items.count
    guard count>0,count+pages.count<=60 else{error=ui("一次最多 60 页");return}
    work(ui("读取照片")){id in
      let start=pages.count,dir=folder
      do {
      for i in 0..<count {
        if cancelled{break}
        busy=(inEnglish ? "Importing \(i+1) / \(count)" : "正在导入 \(i+1) / \(count)")
        let data:Data?
        if let scan {
          data=await Task.detached(priority:.userInitiated){autoreleasepool{scan.imageOfPage(at:i).jpegData(compressionQuality:0.98)}}.value
        }else{data=try await items[i].loadTransferable(type:Data.self)}
        guard let data else{throw Problem((inEnglish ? "Cannot open photo \(i+1)" : "无法打开第 \(i+1) 张照片"))}
        let page=try await Task.detached(priority:.userInitiated){try Paper.store(data,in:dir,camera:scan != nil)}.value
        pages.append(page)
      }
      } catch {
        for page in pages.dropFirst(start) { try? FileManager.default.removeItem(at:page.original.deletingLastPathComponent()) }
        pages.removeSubrange(start...)
        throw error
      }
      if cancelled {
        for page in pages.dropFirst(start) { try? FileManager.default.removeItem(at:page.original.deletingLastPathComponent()) }
        pages.removeSubrange(start...)
        return
      }
      if pages.count>start {index=start;try await refresh(id)}
    }
  }
  private func createPDF(){
    work(ui("生成 PDF")){id in
      var files=[String]()
      for (i,page) in pages.enumerated(){
        if cancelled{return}
        busy=(inEnglish ? "Correcting page \(i+1) / \(pages.count)" : "校正页面 \(i+1) / \(pages.count)")
        let (url,_)=try await Task.detached(priority:.userInitiated){try page.render(false,id)}.value
        files.append(url.path)
      }
      if cancelled{return}
      let inputs=files
      let output=try await Task.detached(priority:.userInitiated){
        try request(["op":"scan_finish","files":inputs,"requestId":id])
      }.value
      cleanup();finish(output)
    }
  }
  private func cleanup(){try? FileManager.default.removeItem(at:folder)}
  @ViewBuilder private var sources:some View{
    if VNDocumentCameraViewController.isSupported {
      Button(ui("拍摄"),systemImage:"camera.fill"){camera=true}.buttonStyle(.borderedProminent)
    }
    PhotosPicker(selection:$picks,maxSelectionCount:max(1,60-pages.count),selectionBehavior:.ordered,matching:.images){
      Label(ui("照片"),systemImage:"photo.on.rectangle")
    }.buttonStyle(.bordered)
  }
  @ViewBuilder private var picture:some View{
    if let image{
      GeometryReader { geo in
        let f=min(geo.size.width/image.size.width,geo.size.height/image.size.height)
        let w=image.size.width*f,h=image.size.height*f
        ZStack(alignment:.topLeading){
          Image(uiImage:image).resizable().frame(width:w,height:h)
          if crop {
            Path { p in
              for i in 0..<4 {
                let xy=CGPoint(x:w*points[i*2],y:h*points[i*2+1])
                if i==0{p.move(to:xy)}else{p.addLine(to:xy)}
              }
              p.closeSubpath()
            }.stroke(.blue,lineWidth:2)
            ForEach(0..<4,id:\.self){ i in
              Circle().fill(.blue).stroke(.white,lineWidth:2).frame(width:20,height:20)
                .frame(width:44,height:44).contentShape(Rectangle())
                .position(x:w*points[i*2],y:h*points[i*2+1])
                .gesture(DragGesture(minimumDistance:0,coordinateSpace:.named("paper")).onChanged{ drag in
                  points[i*2]=min(1,max(0,drag.location.x/w))
                  points[i*2+1]=min(1,max(0,drag.location.y/h))
                })
            }
          }
        }.frame(width:w,height:h).coordinateSpace(name:"paper").frame(maxWidth:.infinity,maxHeight:.infinity)
      }.padding(22)
    } else {Spacer()}
  }
  var body:some View{
    NavigationStack{
      VStack(spacing:10){
        if pages.isEmpty{
          Spacer()
          ContentUnavailableView(ui("扫描纸质文件"),systemImage:"document.viewfinder",description:Text(ui("拍摄或按顺序选择照片，自动找边、校正透视，合成一份 PDF。")))
          HStack{sources}.controlSize(.large)
          Spacer()
        }else{
          picture
          if crop{
            Text(ui("拖动四角贴合纸张边缘")).font(.footnote)
            HStack{
              Button(ui("返回")){crop=false;preview()}
              Spacer()
              Button(ui("应用裁剪")){pages[index].corners=points;crop=false;preview()}.buttonStyle(.borderedProminent)
            }
          }else{
            if pages[index].auto && pages[index].detected==nil && busy.isEmpty {
              Text(ui("未确认纸张边缘，已保留全图")).font(.caption).foregroundStyle(.secondary)
            }
            Picker(ui("滤镜"),selection:Binding(get:{pages.indices.contains(index) ? pages[index].filter:1},
             set:{pages[index].filter=$0;preview()})){
              ForEach(filters.indices,id:\.self){i in Text(filters[i]).tag(i)}
            }.pickerStyle(.segmented)
            HStack{
              Button(ui("上一页"),systemImage:"chevron.left"){index-=1;preview()}.disabled(index==0).labelStyle(.iconOnly)
              Text("\(index+1) / \(pages.count)").monospacedDigit()
              Button(ui("下一页"),systemImage:"chevron.right"){index+=1;preview()}.disabled(index+1==pages.count).labelStyle(.iconOnly)
              Spacer()
              Button(ui("裁边"),systemImage:"crop"){
                points=pages[index].corners ?? pages[index].detected ?? [0,0,1,0,1,1,0,1]
                image=UIImage(contentsOfFile:pages[index].original.path);crop=true
              }
              Menu(ui("更多"),systemImage:"ellipsis.circle"){
                Button(ui("顺时针旋转 90°")){pages[index].turns=(pages[index].turns+1)%4;preview()}
                Button(ui("自动找边")){pages[index].auto=true;pages[index].corners=nil;preview()}
                Button(ui("保留全图")){pages[index].auto=false;pages[index].corners=nil;preview()}
                Button(ui("将滤镜应用于全部页")){let mode=pages[index].filter;for i in pages.indices{pages[i].filter=mode}}
                Button(ui("向前移动")){pages.swapAt(index,index-1);index-=1}.disabled(index==0)
                Button(ui("删除此页"),role:.destructive){
                  let old=pages.remove(at:index)
                  try? FileManager.default.removeItem(at:old.original.deletingLastPathComponent())
                  index=max(0,index-1);if !pages.isEmpty{preview()}
                }
              }.labelStyle(.iconOnly)
            }.controlSize(.large)
            HStack{sources.disabled(pages.count>=60);Spacer();Button(ui("生成 PDF"),action:createPDF).buttonStyle(.borderedProminent)}
          }
        }
      }.padding().disabled(!busy.isEmpty).overlay{
        if !busy.isEmpty{
          VStack{ProgressView(busy);Button(ui("取消")){cancelled=true;token.withCString{bpdf_cancel($0)}}}
            .padding(22).background(.regularMaterial,in:.rect(cornerRadius:16))
        }
      }.navigationTitle(ui("智能扫描")).navigationBarTitleDisplayMode(.inline)
      .toolbar{ToolbarItem(placement:.cancellationAction){Button(ui("关闭")){if pages.isEmpty{cleanup();dismiss()}else{discard=true}}.disabled(!busy.isEmpty)}}
      .confirmationDialog(ui("放弃本次扫描？"),isPresented:$discard){Button(ui("放弃扫描"),role:.destructive){cleanup();dismiss()}}
      .alert(ui("扫描提示"),isPresented:Binding(get:{!error.isEmpty},set:{if !$0{error=""}})){Button(ui("好")){} }message:{Text(error)}
      #if targetEnvironment(simulator) && DEBUG
      .onAppear {
        if ProcessInfo.processInfo.environment["BPDF_SCAN_FIXTURE"]=="1",pages.isEmpty {
          work("读取样本") { id in
            let fixture=FileManager.default.temporaryDirectory.appending(path:"bpdf-ui-sample.jpg")
            let data=try Data(contentsOf:fixture)
            for _ in 0..<2 {pages.append(try Paper.store(data,in:folder,camera:false))}
            try await refresh(id)
          }
        }
      }
      #endif
      .onChange(of:picks){if !picks.isEmpty{let items=picks;picks=[];add(items)}}
      .fullScreenCover(isPresented:$camera){DocumentCamera{scan,message in
        camera=false
        if let scan{add([],scan)}
        if let message{error=message}
      }.ignoresSafeArea()}
    }.interactiveDismissDisabled(!pages.isEmpty || !busy.isEmpty)
  }
}
