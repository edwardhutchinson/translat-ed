//! The German word list, fetched by `scripts/fetch_words.py`.
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::{ErrorKind, Read},
    path::Path,
};

use anyhow::{Context, Result, bail};
use serde::Deserialize;

/// Downloads the word list, when run in the repo.
pub const FETCH_COMMAND: &str = "python3 scripts/fetch_words.py";

const WORD_FIXES: &str = include_str!("../data/word-fixes.csv");

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Word {
    /// Unique, and stays the same when the list is fetched again.
    pub id: String,
    #[serde(rename = "word")]
    pub german: String,
    #[serde(rename = "article")]
    pub gender: Option<Gender>,
    pub plural: Option<String>,
    pub english: Option<String>,
    #[serde(rename = "example_de")]
    pub example: Option<String>,
    #[serde(rename = "example_en")]
    pub example_english: Option<String>,
    /// Counts up from 1: easiest level first, then most common first.
    pub rank: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Gender {
    Der,
    Die,
    Das,
}

impl Word {
    /// "der Hund", or the word alone if it has no article.
    pub fn with_article(&self) -> String {
        match self.gender {
            Some(gender) => format!("{} {}", gender.article(), self.german),
            None => self.german.clone(),
        }
    }
}

impl Gender {
    pub fn article(self) -> &'static str {
        match self {
            Gender::Der => "der",
            Gender::Die => "die",
            Gender::Das => "das",
        }
    }
}

#[derive(Deserialize)]
struct WordFix {
    id: String,
    word: String,
    article: Option<Gender>,
    plural: Option<String>,
}

/// Loads the word list from the data folder, in rank order.
pub fn load(data_dir: &Path) -> Result<Vec<Word>> {
    let path = data_dir.join("words.csv");
    let file = match File::open(&path) {
        Err(error) if error.kind() == ErrorKind::NotFound => bail!(
            "No word list at {}. To fetch it, run this in the translat-ed repo:\n{FETCH_COMMAND}",
            path.display()
        ),
        file => file.with_context(|| format!("Can't open {}", path.display()))?,
    };
    let words = read(file, WORD_FIXES.as_bytes())
        .with_context(|| format!("Can't read {}", path.display()))?;
    if words.iter().all(|word| word.english.is_none()) {
        bail!(
            "The word list at {} is empty. To fetch it again, run this in the translat-ed repo:\n{FETCH_COMMAND}",
            path.display()
        );
    }
    Ok(words)
}

/// Reads words in rank order. Equal ranks keep their order in the file.
///
/// A fix applies when both its ID and word match. Its empty cells change nothing.
pub fn read(words: impl Read, fixes: impl Read) -> Result<Vec<Word>> {
    let fixes = csv::Reader::from_reader(fixes)
        .into_deserialize()
        .map(|fix| fix.map(|fix: WordFix| ((fix.id, fix.word), (fix.article, fix.plural))))
        .collect::<Result<HashMap<_, _>, _>>()?;

    let mut ids = HashSet::new();
    let mut list = Vec::new();
    for word in csv::Reader::from_reader(words).into_deserialize() {
        let mut word: Word = word?;
        if !ids.insert(word.id.clone()) {
            bail!("The word ID {} appears twice", word.id);
        }
        if let Some((gender, plural)) = fixes.get(&(word.id.clone(), word.german.clone())) {
            word.gender = gender.or(word.gender);
            word.plural = plural.clone().or(word.plural);
        }
        word.plural = match word.plural.as_deref() {
            Some("—") => None,
            Some("-") => Some(word.german.clone()),
            _ => word.plural,
        };
        list.push(word);
    }
    list.sort_by_key(|word| word.rank);
    Ok(list)
}
