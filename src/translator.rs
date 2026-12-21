//! Turns German into English and English into German, through a swappable provider.
pub mod apple;

use std::fmt;

use anyhow::Result;

/// A language as a BCP 47 code, like "de" or "en".
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Language(String);

impl Language {
    pub fn new(code: impl Into<String>) -> Self {
        Self(code.into())
    }

    pub fn german() -> Self {
        Self::new("de")
    }

    pub fn english() -> Self {
        Self::new("en")
    }

    pub fn code(&self) -> &str {
        &self.0
    }

    /// The English name for German and English, and the code for others.
    pub fn name(&self) -> String {
        match self.0.as_str() {
            "de" => "German".into(),
            "en" => "English".into(),
            _ => self.to_string(),
        }
    }
}

/// Short and upper case, as in "DE".
impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.to_uppercase())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Direction {
    pub from: Language,
    pub to: Language,
}

impl Direction {
    pub fn new(from: Language, to: Language) -> Self {
        Self { from, to }
    }

    /// English goes to German, and everything else to English.
    pub fn for_text_in(language: Language) -> Self {
        if language == Language::english() {
            Self::new(language, Language::german())
        } else {
            Self::new(language, Language::english())
        }
    }

    pub fn swapped(&self) -> Self {
        Self::new(self.to.clone(), self.from.clone())
    }
}

/// Above this, a language other than German or English is taken at its word.
const SURE_OF_OTHER: f64 = 0.9;
/// Short German words often look English too, so English needs a clear lead.
const SURE_OF_ENGLISH: f64 = 0.65;

/// Picks the text's language from two sets of guesses: one from every language, and one from
/// German and English only. Short German text is often taken for Swedish or Dutch, so other
/// languages count only when the guess is sure.
pub fn pick_language(
    any: &[(String, f64)],
    german_or_english: &[(String, f64)],
) -> Option<Language> {
    if let Some((code, probability)) = any.first()
        && *probability >= SURE_OF_OTHER
    {
        return Some(Language::new(code.clone()));
    }
    let english = german_or_english
        .iter()
        .find(|(code, _)| code == "en")
        .map(|(_, probability)| *probability)?;
    Some(if english >= SURE_OF_ENGLISH {
        Language::english()
    } else {
        Language::german()
    })
}

/// As in "DE → EN".
impl fmt::Display for Direction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} → {}", self.from, self.to)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Translation {
    pub text: String,
    pub from: Language,
    pub to: Language,
}

impl Translation {
    pub fn direction(&self) -> Direction {
        Direction::new(self.from.clone(), self.to.clone())
    }
}

/// A translation provider. Runs off the main thread, so it may block.
pub trait Translator: Send + Sync {
    /// With no direction, the provider detects the language and picks one with
    /// [`Direction::for_text_in`].
    fn translate(&self, text: &str, direction: Option<Direction>) -> Result<Translation>;
}
