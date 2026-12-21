import Foundation
import Translation

// Matches `TranslateStatus` in src/bridge.rs.
private let ok: Int32 = 0
private let notInstalled: Int32 = 1
private let unsupported: Int32 = 2
private let failed: Int32 = 3

/// Translates on device. Sets `output` to the translation, or to an error message when failed.
@_cdecl("bridge_translate")
public func bridgeTranslate(
    _ text: UnsafePointer<CChar>,
    _ from: UnsafePointer<CChar>,
    _ to: UnsafePointer<CChar>,
    _ output: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>
) -> Int32 {
    guard #available(macOS 26.0, *) else {
        output.pointee = rustString("Translation needs macOS 26 or later.")
        return failed
    }
    let text = swiftString(text)
    let source = Locale.Language(identifier: swiftString(from))
    let target = Locale.Language(identifier: swiftString(to))
    let (status, message) = blocking { () async -> (Int32, String) in
        switch await LanguageAvailability().status(from: source, to: target) {
        case .installed: break
        case .supported: return (notInstalled, "")
        case .unsupported: return (unsupported, "")
        @unknown default: return (unsupported, "")
        }
        do {
            let session = TranslationSession(installedSource: source, target: target)
            return (ok, try await session.translate(text).targetText)
        } catch {
            return (failed, error.localizedDescription)
        }
    }
    output.pointee = rustString(message)
    return status
}
