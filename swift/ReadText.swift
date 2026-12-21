import Foundation
import Vision

/// Reads German text in an image (PNG, JPEG, TIFF and the like), on device. Returns 0 and sets
/// `output` to the lines found, with a blank line between paragraphs, or returns 1 and sets it
/// to an error message.
@_cdecl("bridge_read_text")
public func bridgeReadText(
    _ bytes: UnsafePointer<UInt8>,
    _ length: Int,
    _ output: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>
) -> Int32 {
    let request = VNRecognizeTextRequest()
    request.recognitionLevel = .accurate
    // English second, so English lines in a German screenshot aren't corrected into German.
    request.recognitionLanguages = ["de-DE", "en-US"]
    request.usesLanguageCorrection = true
    let handler = VNImageRequestHandler(data: Data(bytes: bytes, count: length))
    do {
        try handler.perform([request])
    } catch {
        output.pointee = rustString(error.localizedDescription)
        return 1
    }
    let lines = (request.results ?? []).compactMap { observation in
        observation.topCandidates(1).first.map { (box: observation.boundingBox, text: $0.string) }
    }
    output.pointee = rustString(withParagraphs(lines))
    return 0
}

/// A gap between lines this many line heights tall, or more, starts a new paragraph.
private let paragraphGap = 0.75

/// Joins the lines, with a blank line where the gap above a line is clearly bigger than normal.
private func withParagraphs(_ lines: [(box: CGRect, text: String)]) -> String {
    let heights = lines.map { $0.box.height }.sorted()
    let lineHeight = heights.isEmpty ? 0 : heights[heights.count / 2]
    var text = ""
    for (index, line) in lines.enumerated() {
        if index > 0 {
            // Vision's boxes start at the bottom left, so the line above has the bigger y.
            let gap = lines[index - 1].box.minY - line.box.maxY
            text += gap >= lineHeight * paragraphGap ? "\n\n" : "\n"
        }
        text += line.text
    }
    return text
}
