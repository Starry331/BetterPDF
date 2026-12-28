import SwiftUI
import UIKit

/// UIKit handles the continuous pinch, momentum, and double-tap focal point.
/// A new bitmap is fitted only on page changes and viewport resizes.
struct PageCanvas: UIViewRepresentable {
  let image: UIImage
  let page: Int
  var turn: (Int) -> Void
  var select: ((CGFloat,CGFloat) -> Void)?

  final class Viewport: UIScrollView, UIScrollViewDelegate {
    let paper = UIImageView()
    var turn: ((Int) -> Void)?
    var select: ((CGFloat,CGFloat) -> Void)?
    private var fitted = CGSize.zero
    private var page: Int?
    init() {
      super.init(frame: .zero)
      delegate = self
      backgroundColor = .clear
      contentInsetAdjustmentBehavior = .never
      maximumZoomScale = 5
      bouncesZoom = true
      showsHorizontalScrollIndicator = false
      showsVerticalScrollIndicator = false
      paper.layer.shadowColor = UIColor.black.cgColor
      paper.layer.shadowOpacity = 0.12
      paper.layer.shadowRadius = 5
      paper.layer.shadowOffset = CGSize(width: 0, height: 2)
      addSubview(paper)
      let tap = UITapGestureRecognizer(target: self, action: #selector(doubleTap(_:)))
      tap.numberOfTapsRequired = 2
      addGestureRecognizer(tap)
      let pick = UITapGestureRecognizer(target:self, action:#selector(selectObject(_:)))
      pick.require(toFail: tap)
      pick.cancelsTouchesInView = false
      addGestureRecognizer(pick)
      for direction: UISwipeGestureRecognizer.Direction in [.left, .right] {
        let swipe = UISwipeGestureRecognizer(target: self, action: #selector(swipe(_:)))
        swipe.direction = direction
        addGestureRecognizer(swipe)
      }
    }
    required init?(coder: NSCoder) { nil }
    @objc func doubleTap(_ tap: UITapGestureRecognizer) {
      paper.layer.removeAnimation(forKey: "page-turn")
      let animate = !UIAccessibility.isReduceMotionEnabled
      if zoomScale > 1.01 {
        setZoomScale(1, animated: animate)
        return
      }
      let p = tap.location(in: paper)
      let w = bounds.width / 2.4
      let h = bounds.height / 2.4
      zoom(to: CGRect(x: p.x - w / 2, y: p.y - h / 2, width: w, height: h), animated: animate)
    }
    @objc func selectObject(_ gesture: UITapGestureRecognizer) {
      let point = gesture.location(in:paper)
      if let select, paper.bounds.contains(point) {
        select(point.x / paper.bounds.width, point.y / paper.bounds.height)
      }
    }
    @objc func swipe(_ gesture: UISwipeGestureRecognizer) {
      if zoomScale <= 1.01 { turn?(gesture.direction == .left ? 1 : -1) }
    }
    func scrollViewWillBeginZooming(_ scrollView: UIScrollView, with view: UIView?) {
      paper.layer.removeAnimation(forKey: "page-turn")
    }
    func viewForZooming(in scrollView: UIScrollView) -> UIView? { paper }
    func scrollViewDidZoom(_ scrollView: UIScrollView) { centerPaper() }
    func centerPaper() {
      let x = max(0, (bounds.width - paper.frame.width) / 2)
      let y = max(0, (bounds.height - paper.frame.height) / 2)
      let target = UIEdgeInsets(top: y, left: x, bottom: y, right: x)
      if contentInset != target { contentInset = target }
    }
    func show(_ image: UIImage, on number: Int) {
      guard paper.image !== image else { return }
      let previous = page
      let refit = number != previous || paper.image?.size != image.size
      paper.layer.removeAnimation(forKey: "page-turn")
      paper.image = image
      page = number
      if refit {
        fitted = .zero
        setNeedsLayout()
      }
      guard let previous, previous != number, !UIAccessibility.isReduceMotionEnabled else { return }
      // Animate only the new layer. Avoid a full-page snapshot and never change the
      // actual zoom transform or the scroll view's gesture coordinates.
      let shift = CABasicAnimation(keyPath: "position.x")
      shift.isAdditive = true
      shift.fromValue = previous < number ? 9 : -9
      shift.toValue = 0
      let fade = CABasicAnimation(keyPath: "opacity")
      fade.fromValue = 0.82
      fade.toValue = 1
      let group = CAAnimationGroup()
      group.duration = 0.135
      shift.duration = group.duration
      fade.duration = group.duration
      group.timingFunction = CAMediaTimingFunction(controlPoints: 0.18, 0.78, 0.22, 1)
      group.animations = [shift, fade]
      paper.layer.add(group, forKey: "page-turn")
    }
    override func layoutSubviews() {
      super.layoutSubviews()
      guard let size = paper.image?.size, bounds.width > 24, bounds.height > 24,
        bounds.size != fitted
      else { return }
      fitted = bounds.size
      setZoomScale(1, animated: false)
      let factor = min((bounds.width - 20) / size.width, (bounds.height - 20) / size.height)
      paper.frame = CGRect(
        origin: .zero, size: CGSize(width: size.width * factor, height: size.height * factor))
      paper.layer.shadowPath = UIBezierPath(rect: paper.bounds).cgPath
      contentSize = paper.frame.size
      centerPaper()
      contentOffset = CGPoint(x: -contentInset.left, y: -contentInset.top)
    }
  }
  func makeUIView(context: Context) -> Viewport { Viewport() }
  func updateUIView(_ view: Viewport, context: Context) {
    view.turn = turn
    view.select = select
    view.show(image, on: page)
    view.isAccessibilityElement = true
    view.accessibilityLabel = (inEnglish ? "Page \(page+1)" : "第 \(page+1) 页")
    view.accessibilityIdentifier = "page-canvas"
  }
}

struct ActionButton: View {
  let title: String
  let symbol: String
  var action: () -> Void
  var body: some View {
    Button(action: action) {
      VStack(spacing: 4) {
        Image(systemName: symbol).font(.system(size: 19, weight: .medium)).frame(height: 22)
        Text(title).font(.caption2.weight(.medium)).lineLimit(1).minimumScaleFactor(0.75)
      }.frame(maxWidth: .infinity, minHeight: 51).contentShape(Rectangle())
    }.buttonStyle(.plain).accessibilityLabel(title)
  }
}

struct ExportResult: View {
  let file: URL
  let message: String
  let before: Int64?
  let after: Int64?
  let outputID: UUID?
  var comparison:[String] = []
  var review:[Payload] = []
  var document:Payload = [:]
  @Environment(\.dismiss) private var dismiss
  @State private var sharing = false
  @State private var saving = false
  @State private var saved = false
  var body: some View {
    NavigationStack {
      ScrollView {
        VStack(spacing: 12) {
          Image(systemName: "checkmark.circle.fill").font(.system(size: 42)).foregroundStyle(.green)
          Text(saved ? ui("已保存到文件") : ui("副本已生成")).font(.title2.bold()).accessibilityIdentifier(
            "result-ready")
          Text(file.lastPathComponent).lineLimit(2).truncationMode(.middle)
          if let after {
            if let before, before > 0 {
              let saved = 100.0 * Double(before - after) / Double(before)
              VStack(spacing: 6) {
                Text(
                  ByteCountFormatter.string(fromByteCount: before, countStyle: .file) + " → "
                    + ByteCountFormatter.string(fromByteCount: after, countStyle: .file)
                ).font(.headline.monospacedDigit())
                Text(before == after ? ui("大小未变") : String(format: ui("减少 %.1f%%"), saved)).font(
                  .subheadline.weight(.semibold)
                ).foregroundStyle(before == after ? Color.secondary : Color.green)
              }.accessibilityElement(children: .combine).accessibilityIdentifier("size-comparison")
            } else {
              Text(ByteCountFormatter.string(fromByteCount: after, countStyle: .file))
                .foregroundStyle(.secondary)
            }
          }
          if !review.isEmpty { ConversionReview(items:review,document:document) }
          if comparison.count == 2 { PageComparison(paths:comparison) }
          if !message.isEmpty {
            Text(message).font(.footnote).foregroundStyle(.secondary).multilineTextAlignment(
              .center)
          }
          Button {
            saving = true
          } label: {
            Label(ui("存储到文件"), systemImage: "folder").frame(maxWidth: .infinity)
          }
          .buttonStyle(.borderedProminent).controlSize(.large).padding(.top, 6)
          .accessibilityIdentifier("save-file")
          Button {
            sharing = true
          } label: {
            Label(ui("分享副本"), systemImage: "square.and.arrow.up").frame(maxWidth: .infinity)
          }
          .controlSize(.large).buttonStyle(.bordered)
        }.padding(.horizontal, 24)
      }
      .toolbar { Button(ui("完成")) { dismiss() }.accessibilityIdentifier("result-done") }
      .sheet(isPresented: $sharing) { Share(url: file) }
      .sheet(isPresented: $saving) {
        SaveCopy(file: file) { url in
          if let outputID { Task { try? await RecentFiles.shared.saved(outputID, at: url) } }
          saved = true
          saving = false
        }
      }
    }.presentationDetents([.height(445), .large]).presentationDragIndicator(.visible)
  }
}

struct SaveCopy: UIViewControllerRepresentable {
  let file: URL
  let saved: (URL) -> Void
  class Coordinator: NSObject, UIDocumentPickerDelegate {
    let saved: (URL) -> Void
    init(_ saved: @escaping (URL) -> Void) { self.saved = saved }
    func documentPicker(
      _ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]
    ) {
      if let destination = urls.first { saved(destination) }
    }
  }
  func makeCoordinator() -> Coordinator { Coordinator(saved) }
  func makeUIViewController(context: Context) -> UIDocumentPickerViewController {
    let picker = UIDocumentPickerViewController(forExporting: [file], asCopy: true)
    picker.delegate = context.coordinator
    return picker
  }
  func updateUIViewController(_ picker: UIDocumentPickerViewController, context: Context) {}
}
