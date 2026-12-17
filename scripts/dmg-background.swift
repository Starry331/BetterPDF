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
  NSGraphicsContext.restoreGraphicsState()
  representations.append(image)
}
try NSBitmapImageRep.tiffRepresentationOfImageReps(in: representations)!
  .write(to: URL(fileURLWithPath: CommandLine.arguments[1]))
