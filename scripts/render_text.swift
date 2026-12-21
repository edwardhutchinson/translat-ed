// Renders German text to a small PNG, as a stand-in screenshot for the OCR test.
// Run: swift scripts/render_text.swift tests/fixtures/german.png
import AppKit

let lines = ["Der Blorf schläft unter dem Tisch.", "Die Katze trinkt warme Milch."]
let font = NSFont.systemFont(ofSize: 18)
let attributes: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: NSColor.black]
let (width, height, lineHeight) = (360, 70, 26)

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

let path = CommandLine.arguments[1]
try! bitmap.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: path))
