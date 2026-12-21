import NaturalLanguage

/// The main language of the text as a BCP 47 code, or null if it can't tell.
@_cdecl("bridge_detect_language")
public func bridgeDetectLanguage(_ text: UnsafePointer<CChar>) -> UnsafeMutablePointer<CChar>? {
    let recognizer = NLLanguageRecognizer()
    recognizer.processString(swiftString(text))
    guard let language = recognizer.dominantLanguage, language != .undetermined else {
        return nil
    }
    return rustString(language.rawValue)
}
