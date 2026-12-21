//! Made-up words, a Vocab tool that keeps its progress in a given folder, fake translator
//! and OCR providers, and helpers for driving a window.
#![allow(dead_code)]
use std::{cell::Cell, path::Path, rc::Rc};

use chrono::{DateTime, Utc};
use gpui_kit::{
    AnyWindowHandle, App, AppContext, TestAppContext, Window,
    test::{TestQueryExt, TestWindowExt},
};
use translat_ed::{
    deck::Deck,
    ocr::Ocr,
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

/// Image bytes the fake OCR knows. Any other bytes fail to read.
pub const GERMAN_IMAGE: &[u8] = b"german image";
pub const BLANK_IMAGE: &[u8] = b"blank image";

#[derive(Default)]
pub struct FakeOcr {
    pub calls: std::sync::Mutex<Vec<Vec<u8>>>,
}

impl Ocr for FakeOcr {
    fn read(&self, image: &[u8]) -> anyhow::Result<String> {
        self.calls.lock().unwrap().push(image.to_owned());
        match image {
            GERMAN_IMAGE => Ok(GERMAN.to_owned()),
            BLANK_IMAGE => Ok(String::new()),
            _ => anyhow::bail!("Not an image"),
        }
    }
}

pub fn translate(translator: &std::sync::Arc<FakeTranslator>) -> Tool {
    translate_with(translator, &Default::default())
}

pub fn translate_with(
    translator: &std::sync::Arc<FakeTranslator>,
    ocr: &std::sync::Arc<FakeOcr>,
) -> Tool {
    translat_ed::translate::tool_with(translator.clone(), ocr.clone())
}

/// Renders the window, then runs the test in it.
pub fn run<T>(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    test: impl FnOnce(&mut Window, &mut App) -> T,
) -> T {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        test(window, cx)
    })
    .unwrap()
}

/// The label of a visible element.
pub fn text(window: &Window, id: &'static str) -> String {
    let field = window.find(id);
    assert!(field.visible(), "{id} is hidden");
    field.label().unwrap().to_owned()
}

/// What's in Translate's text box.
pub fn input(window: &Window) -> String {
    window
        .find_by_label("Text to translate")
        .value()
        .unwrap()
        .to_owned()
}
