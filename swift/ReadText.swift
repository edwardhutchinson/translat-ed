import Foundation
import Vision

/// Reads German text in an image (PNG, JPEG, TIFF and the like), on device. Returns 0 and sets
/// `output` to the lines found, or returns 1 and sets it to an error message.
@_cdecl("bridge_read_text")
public func bridgeReadText(
    _ bytes: UnsafePointer<UInt8>,
    _ length: Int,
    _ output: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>
) -> Int32 {
    let request = VNRecognizeTextRequest()
    request.recognitionLevel = .accurate
    request.recognitionLanguages = ["de-DE"]
    request.usesLanguageCorrection = true
    let handler = VNImageRequestHandler(data: Data(bytes: bytes, count: length))
    do {
        try handler.perform([request])
    } catch {
        output.pointee = rustString(error.localizedDescription)
        return 1
    }
    let lines = (request.results ?? []).compactMap { $0.topCandidates(1).first?.string }
    output.pointee = rustString(lines.joined(separator: "\n"))
    return 0
}
