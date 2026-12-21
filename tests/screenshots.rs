//! Renders each screen to `target/screenshots/` with no visible window.
mod support;

use std::{cell::Cell, path::Path, rc::Rc, sync::Arc};

use chrono::TimeDelta;

use gpui_kit::{
    ClipboardItem, HeadlessAppContext, Image, ImageFormat, Pixels, Size, Window,
    assets::Assets,
    base::Root,
    component::{Theme, ThemeMode},
    platform, px, size,
    test::{TestQueryExt, TestWindowExt},
};
use support::{
    BLANK_IMAGE, FakeOcr, FakeTranslator, GERMAN, GERMAN_IMAGE, clock, translate_with, vocab, words,
};
use translat_ed::{
    capture::{self, Capture},
    deck::{Deck, Direction::GermanToEnglish, Grade::Good, UNLOCK_GAP},
    shell::Shell,
    tool::Tool,
    vocab::{open_deck, tool_with},
    words::Word,
};

const HEADER: &str = "id,word,article,plural,english,example_de,example_en,rank\n";

const DER: &str =
    "a,Hund,der,Hunde,dog,Der Hund schläft unter dem Tisch.,The dog sleeps under the table.,1";
const DIE: &str = "a,Tür,die,Türen,door,Bitte mach die Tür zu.,Please close the door.,1";
const DAS: &str =
    "a,Mädchen,das,Mädchen,girl,Das Mädchen liest ein Buch.,The girl is reading a book.,1";
const LONG: &str = "a,Überraschungsgeburtstagsfeier,die,Überraschungsgeburtstagsfeiern,\
    \"surprise birthday party, a party that nobody tells the guest of honour about\",\
    \"Für meine Großmutter haben wir am Wochenende heimlich eine große Feier mit allen Nachbarn und Freunden vorbereitet.\",\
    \"At the weekend we secretly prepared a big party for my grandmother with all of the neighbours and friends.\",1";
const NO_EXTRAS: &str = "a,oft,,,often,,,1";
const NO_ARTICLE: &str = "a,Österreich,,,Austria,Österreich ist schön.,Austria is beautiful.,1";

const NOW: &str = "a,jetzt,,,now,Ich gehe jetzt.,I'm going now.,1
b,nun,,,now,,,2
c,nunmehr,,,now,,,3";
/// A big group of words with the same English, made up, and a long English phrase.
const CROWD: &str = "a,Verwaltungsangestellte,die,Verwaltungsangestellten,\
    \"to give sb the task of doing sth, hire a firm\",,,1
b,beauftragen,,,\"to give sb the task of doing sth, hire a firm\",,,2
c,Auftragsvergabe,,,\"to give sb the task of doing sth, hire a firm\",,,3
d,anheuern,,,\"to give sb the task of doing sth, hire a firm\",,,4
e,verpflichten,,,\"to give sb the task of doing sth, hire a firm\",,,5
f,Beschäftigungsverhältnis,,,\"to give sb the task of doing sth, hire a firm\",,,6
g,engagieren,,,\"to give sb the task of doing sth, hire a firm\",,,7
h,Dienstleistungsunternehmen,,,\"to give sb the task of doing sth, hire a firm\",,,8";
/// Made up, with case twins as in erste and die Erste.
const TWINS: &str = "a,blorst,,,first,,,1
b,Blorst,die,,first,,,2
c,zuerst,,,first,,,3";

const DEFAULT: (f32, f32) = (960., 640.);
const SMALLEST: (f32, f32) = (640., 480.);

/// Which way the first word is asked. English unlocks it and removes the other words first.
#[derive(Clone, Copy)]
enum Start {
    German,
    English,
}
use Start::*;

/// The first card's direction, a name, the words, the keys to press and the window size.
type Shot = (
    Start,
    &'static str,
    &'static str,
    &'static [&'static str],
    (f32, f32),
);

const CARDS: &[Shot] = &[
    (German, "der-front", DER, &[], DEFAULT),
    (German, "der-back", DER, &["space"], DEFAULT),
    (German, "die-back", DIE, &["space"], DEFAULT),
    (German, "das-front", DAS, &[], DEFAULT),
    (German, "das-back", DAS, &["space"], DEFAULT),
    (German, "long-front", LONG, &[], SMALLEST),
    (German, "long-back", LONG, &["space"], SMALLEST),
    (German, "long-back-large", LONG, &["space"], DEFAULT),
    (German, "no-extras-back", NO_EXTRAS, &["space"], DEFAULT),
    (German, "no-article-back", NO_ARTICLE, &["space"], DEFAULT),
    (German, "confirm-front", DER, &["k"], DEFAULT),
    (German, "confirm-back", DIE, &["space", "k"], DEFAULT),
    (German, "confirm-small", LONG, &["space", "k"], SMALLEST),
    (German, "all-retired", DER, &["k", "enter"], DEFAULT),
    (English, "english-front", DER, &[], DEFAULT),
    (English, "english-back", DER, &["space"], DEFAULT),
    (English, "english-die-back", DIE, &["space"], DEFAULT),
    (English, "english-hint-front", NOW, &[], DEFAULT),
    (English, "english-hint-back", NOW, &["space"], DEFAULT),
    (English, "english-crowd-front", CROWD, &[], SMALLEST),
    (English, "english-long-front", LONG, &[], SMALLEST),
    (English, "english-confirm", DER, &["k"], SMALLEST),
    (English, "english-twin-front", TWINS, &[], DEFAULT),
];

fn main() {
    for &(start, name, word, keys, window_size) in CARDS {
        let words = words(&format!("{HEADER}{word}\n"));
        let tool = |dir: &Path| {
            if let English = start {
                ask_first_word_from_english(dir, &words);
            }
            vocab(dir, words.clone(), &clock())
        };
        screenshot(name, tool, window_size, |_| {}, &presses(keys));
    }

    let tool = |dir: &Path| vocab(dir, words(&format!("{HEADER}{DER}\n")), &clock());
    let break_saving = |dir: &Path| {
        rusqlite::Connection::open(dir.join("progress.db"))
            .unwrap()
            .execute_batch(
                "CREATE TRIGGER IF NOT EXISTS full BEFORE INSERT ON reviews
                 BEGIN SELECT RAISE(ABORT, 'disk is full'); END",
            )
            .unwrap()
    };
    screenshot(
        "save-error",
        tool,
        SMALLEST,
        break_saving,
        &presses(&["space", "3"]),
    );

    let tool = |dir: &Path| {
        let missing = dir.join("translat-ed");
        tool_with(move || open_deck(&missing))
    };
    screenshot("no-word-list", tool, SMALLEST, |_| {}, &[]);

    let translator = Arc::new(FakeTranslator::default());
    let ocr = Arc::new(FakeOcr::default());
    let tool = |_: &Path| translate_with(&translator, &ocr);
    let translating = [Type(GERMAN), Press("cmd-enter")];
    let translated = [Type(GERMAN), Press("cmd-enter"), Wait];
    screenshot("translate-empty", tool, DEFAULT, |_| {}, &[]);
    screenshot("translate-translating", tool, DEFAULT, |_| {}, &translating);
    screenshot("translate-result", tool, DEFAULT, |_| {}, &translated);
    screenshot(
        "translate-result-small",
        tool,
        SMALLEST,
        |_| {},
        &translated,
    );
    let missing_packs = [Type("Fehlt"), Press("cmd-enter"), Wait];
    screenshot("translate-error", tool, DEFAULT, |_| {}, &missing_packs);
    screenshot(
        "translate-reading",
        tool,
        DEFAULT,
        |_| {},
        &[Paste(GERMAN_IMAGE)],
    );
    let pasted = [Paste(GERMAN_IMAGE), Wait];
    screenshot("translate-image", tool, DEFAULT, |_| {}, &pasted);
    let blank = [Paste(BLANK_IMAGE), Wait];
    screenshot("translate-no-text", tool, DEFAULT, |_| {}, &blank);
    screenshot(
        "translate-no-permission",
        tool,
        DEFAULT,
        |_| {},
        &[NoPermission],
    );
}

/// Something to do in the window before the screenshot.
#[derive(Clone, Copy)]
enum Step {
    Press(&'static str),
    Type(&'static str),
    /// Pastes an image with these bytes.
    Paste(&'static [u8]),
    /// Delivers a screen capture made without Screen Recording permission.
    NoPermission,
    /// Lets background work, like a translation, finish.
    Wait,
}
use Step::*;

fn presses(keys: &[&'static str]) -> Vec<Step> {
    keys.iter().map(|key| Press(key)).collect()
}

/// Passes the first word a week apart, then removes the others.
fn ask_first_word_from_english(dir: &Path, words: &[Word]) {
    let now = clock().get();
    let week_ago = now - UNLOCK_GAP - TimeDelta::hours(1);
    let time = Rc::new(Cell::new(week_ago));
    let clock = time.clone();
    let mut deck = Deck::open(dir, words.to_vec(), move || clock.get()).unwrap();
    deck.grade(&words[0].id, GermanToEnglish, Good).unwrap();
    time.set(now - TimeDelta::hours(1));
    deck.grade(&words[0].id, GermanToEnglish, Good).unwrap();
    for word in &words[1..] {
        deck.retire(&word.id).unwrap();
    }
}

/// Each theme starts from an empty data folder.
fn screenshot(
    name: &str,
    tool: impl Fn(&Path) -> Tool,
    (width, height): (f32, f32),
    before_keys: impl Fn(&Path),
    steps: &[Step],
) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/screenshots");
    std::fs::create_dir_all(&dir).unwrap();

    let images = [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)].map(|(suffix, mode)| {
        let mut cx = HeadlessAppContext::with_platform(
            platform::current_platform(true).text_system(),
            Arc::new(Assets),
            platform::current_headless_renderer,
        );
        cx.update(translat_ed::init);
        let data_dir = tempfile::tempdir().unwrap();
        let tool = tool(data_dir.path());
        let opening = cx.update(|cx| translat_ed::open_window(vec![tool], cx));
        cx.run_until_parked();
        let window = cx.update(|cx| cx.windows()[0]);
        drop(opening);
        cx.update(|cx| Theme::change(mode, None, cx));
        before_keys(data_dir.path());
        let window_size = size(px(width), px(height));
        cx.update_window(window, |_, window, cx| {
            window.resize(window_size);
            window.bounds_changed(cx);
        })
        .unwrap();
        for &step in steps {
            if let Wait = step {
                cx.run_until_parked();
                continue;
            }
            if let Paste(bytes) = step {
                let image = Image::from_bytes(ImageFormat::Png, bytes.to_vec());
                cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_image(&image)));
            }
            cx.update_window(window, |root, window, cx| {
                window.render_frame(cx);
                match step {
                    NoPermission => {
                        let root = root.downcast::<Root>().unwrap();
                        let shell = root.read(cx).view().clone().downcast::<Shell>().unwrap();
                        shell.update(cx, |shell, cx| {
                            capture::show(Capture::NoPermission, shell, window, cx)
                        })
                    }
                    Press(key) => window.press(key, cx),
                    Type(text) => window.input(text, cx),
                    Paste(_) => window.press("cmd-v", cx),
                    Wait => {}
                }
            })
            .unwrap();
        }
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            check_everything_fits(name, window, window_size);
        })
        .unwrap();

        let image = cx.capture_screenshot(window).unwrap();
        let first = image.get_pixel(0, 0);
        assert!(
            image.pixels().any(|pixel| pixel != first),
            "{name} is blank"
        );
        let path = dir.join(format!("{name}-{suffix}.png"));
        image.save(&path).unwrap();
        println!("{}", path.display());
        image
    });
    assert!(images[0] != images[1], "{name} looks the same in the dark");
}

fn check_everything_fits(name: &str, window: &Window, window_size: Size<Pixels>) {
    assert_eq!(window.viewport_size(), window_size);
    let card = window.try_find("card").map(|card| card.bounds());
    for element in window.elements() {
        let (bounds, label) = (element.bounds(), element.label().unwrap_or_default());
        let in_card = element.path().iter().any(|id| *id == "card".into());
        let bottom = card
            .filter(|_| in_card)
            .map_or(window_size.height, |card| card.bottom());
        assert!(
            bounds.right() <= window_size.width && bounds.bottom() <= bottom,
            "{name}: {label:?} doesn't fit, {bounds:?}"
        );
    }
}
