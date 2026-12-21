//! Made-up words, a Vocab tool that keeps its progress in a given folder, and a fake translator.
#![allow(dead_code)]
use std::{cell::Cell, path::Path, rc::Rc};

use chrono::{DateTime, Utc};
use translat_ed::{
    deck::Deck,
    tool::Tool,
    translator::{Direction, Language, Translation, Translator, apple::NotInstalled},
    vocab,
    words::Word,
};

pub const WORDS: &str = "\
id,word,article,plural,english,example_de,example_en,rank
hund,Hund,der,Hunde,dog,Der Hund schläft unter dem Tisch.,The dog sleeps under the table.,1
tuer,Tür,die,Türen,door,Bitte mach die Tür zu.,Please close the door.,2
maedchen,Mädchen,das,Mädchen,girl,Das Mädchen liest ein Buch.,The girl is reading a book.,3
oft,oft,,,often,,,4
milch,Milch,die,,milk,,,5
";

pub type Clock = Rc<Cell<DateTime<Utc>>>;

pub fn clock() -> Clock {
    Rc::new(Cell::new(
        DateTime::from_timestamp(1_800_000_000, 0).unwrap(),
    ))
}

pub fn words(csv: &str) -> Vec<Word> {
    translat_ed::words::read(csv.as_bytes(), "id,word,article,plural\n".as_bytes()).unwrap()
}

pub fn vocab(dir: &Path, words: Vec<Word>, clock: &Clock) -> Tool {
    let (dir, clock) = (dir.to_owned(), clock.clone());
    vocab::tool_with(move || {
        let clock = clock.clone();
        Deck::open(&dir, words.clone(), move || clock.get())
    })
}

/// Knows a few made-up sentences. "Kaputt" fails, and "Fehlt" has no language pack.
#[derive(Default)]
pub struct FakeTranslator {
    pub calls: std::sync::Mutex<Vec<(String, Option<Direction>)>>,
}

pub const GERMAN: &str = "Der Blorf schläft.";
pub const ENGLISH: &str = "The blorf sleeps.";

impl Translator for FakeTranslator {
    fn translate(&self, text: &str, direction: Option<Direction>) -> anyhow::Result<Translation> {
        self.calls
            .lock()
            .unwrap()
            .push((text.to_owned(), direction.clone()));
        let direction = direction.unwrap_or_else(|| {
            let english = text.starts_with("The ");
            Direction::for_text_in(Language::new(if english { "en" } else { "de" }))
        });
        match text {
            "Kaputt" => anyhow::bail!("The translator broke"),
            "Fehlt" => return Err(NotInstalled(direction).into()),
            _ => {}
        }
        let text = match (text, direction.to.code()) {
            (GERMAN, "en") => ENGLISH.to_owned(),
            (ENGLISH, "de") => GERMAN.to_owned(),
            (text, to) => format!("{text} in {to}"),
        };
        Ok(Translation {
            text,
            from: direction.from,
            to: direction.to,
        })
    }
}

pub fn translate(translator: &std::sync::Arc<FakeTranslator>) -> Tool {
    translat_ed::translate::tool_with(translator.clone())
}
