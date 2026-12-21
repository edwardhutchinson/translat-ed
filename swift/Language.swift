import NaturalLanguage

/// Likely languages of the text, one "code probability" pair per line, most likely first.
/// When `german_or_english` is set, only those two are considered.
@_cdecl("bridge_language_guesses")
public func bridgeLanguageGuesses(
    _ text: UnsafePointer<CChar>,
    _ germanOrEnglish: Bool
) -> UnsafeMutablePointer<CChar> {
    let recognizer = NLLanguageRecognizer()
    if germanOrEnglish {
        recognizer.languageConstraints = [.german, .english]
    }
    recognizer.processString(swiftString(text))
    let lines = recognizer.languageHypotheses(withMaximum: 3)
        .sorted { $0.value > $1.value }
        .map { "\($0.key.rawValue) \($0.value)" }
    return rustString(lines.joined(separator: "\n"))
}
