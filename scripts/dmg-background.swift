// SPDX-License-Identifier: AGPL-3.0-only
// Finder positions icons in points. Include both pixel densities in the TIFF.
import AppKit

let canvas = NSSize(width: 560, height: 280)
var representations: [NSImageRep] = []
for scale in [1, 2] {
  let image = NSBitmapImageRep(
    bitmapDataPlanes: nil, pixelsWide: 560 * scale, pixelsHigh: 280 * scale,
    bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
    colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
  image.size = canvas
  NSGraphicsContext.saveGraphicsState()
  NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: image)
  NSColor(srgbRed: 0.972, green: 0.979, blue: 0.995, alpha: 1).setFill()
  NSRect(origin: .zero, size: canvas).fill()
  let path = NSBezierPath()
  path.lineWidth = 6
  path.lineCapStyle = .round
  path.lineJoinStyle = .round
  path.move(to: NSPoint(x: 247, y: 152))
  path.line(to: NSPoint(x: 313, y: 152))
  path.move(to: NSPoint(x: 293, y: 172))
  path.line(to: NSPoint(x: 313, y: 152))
  path.line(to: NSPoint(x: 293, y: 132))
  NSColor(srgbRed: 0.34, green: 0.49, blue: 0.87, alpha: 1).setStroke()
  path.stroke()

  // Keep the installation instructions visible without another Finder item.
  func caption(_ label: String, y: CGFloat, size: CGFloat, emphasis: Bool = false) {
    let attrs: [NSAttributedString.Key: Any] = [
      .font: NSFont.systemFont(ofSize: size, weight: emphasis ? .semibold : .regular),
      .foregroundColor: NSColor(srgbRed: 0.18, green: 0.26, blue: 0.42, alpha: 1),
    ]
    let text = label as NSString
    let width = text.size(withAttributes: attrs).width
    precondition(width <= canvas.width - 28)
    text.draw(at: NSPoint(x: (canvas.width - width) / 2, y: y), withAttributes: attrs)
  }
  caption("拖入应用程序后打开   ·   Drag to Applications, then open BPDF", y: 237, size: 14, emphasis: true)
  caption("首次打开受阻且已确认来源？系统设置 → 隐私与安全 → 仍要打开", y: 34, size: 13)
  caption("Blocked a trusted copy? System Settings → Privacy & Security → Open Anyway", y: 15, size: 12)
  NSGraphicsContext.restoreGraphicsState()
  representations.append(image)
}
try NSBitmapImageRep.tiffRepresentationOfImageReps(in: representations)!
  .write(to: URL(fileURLWithPath: CommandLine.arguments[1]))
