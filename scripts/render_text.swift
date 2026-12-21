// Renders lines of text to a small PNG, as a stand-in screenshot for the OCR test. An empty line
// leaves a gap, as between paragraphs.
// Run: swift scripts/render_text.swift tests/fixtures/german.png "Erste Zeile." "Zweite Zeile."
import AppKit

let path = CommandLine.arguments[1]
let lines = Array(CommandLine.arguments.dropFirst(2))
let font = NSFont.systemFont(ofSize: 18)
let attributes: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: NSColor.black]
let lineHeight = 26
let width = 12 + Int(lines.map { ($0 as NSString).size(withAttributes: attributes).width }.max() ?? 0) + 12
let height = 12 + lineHeight * lines.count + 12

let bitmap = NSBitmapImageRep(
    bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height, bitsPerSample: 8,
    samplesPerPixel: 1, hasAlpha: false, isPlanar: false, colorSpaceName: .deviceWhite,
    bytesPerRow: 0, bitsPerPixel: 0)!
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
NSColor.white.setFill()
NSRect(x: 0, y: 0, width: width, height: height).fill()
for (index, line) in lines.enumerated() {
    let y = height - 12 - lineHeight * (index + 1) + 4
    line.draw(at: NSPoint(x: 12, y: y), withAttributes: attributes)
}
NSGraphicsContext.current = nil

try! bitmap.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: path))
