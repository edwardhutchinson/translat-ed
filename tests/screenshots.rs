//! Renders each screen to `target/screenshots/` with no visible window.
mod support;

use std::{path::Path, sync::Arc};

use gpui_kit::{
    HeadlessAppContext, Pixels, Size, Window,
    assets::Assets,
    component::{Theme, ThemeMode},
    platform, px, size,
    test::{TestQueryExt, TestWindowExt},
};
use support::{clock, vocab, words};
use translat_ed::{
    tool::Tool,
    vocab::{open_deck, tool_with},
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
/// Easy unlocks the first word, and removing the others brings it back from English.
const TO_ENGLISH: &[&str] = &["space", "4", "k", "enter", "k", "enter"];
const TO_ENGLISH_BACK: &[&str] = &["space", "4", "k", "enter", "k", "enter", "space"];
const TO_ENGLISH_CONFIRM: &[&str] = &["space", "4", "k", "enter", "k", "enter", "k"];
const TO_ENGLISH_PAST_SEVEN: &[&str] = &[
    "space", "4", "k", "enter", "k", "enter", "k", "enter", "k", "enter", "k", "enter", "k",
    "enter", "k", "enter",
];

const DEFAULT: (f32, f32) = (960., 640.);
const SMALLEST: (f32, f32) = (640., 480.);

/// A name, a word, the keys to press and the window size.
type Shot = (
    &'static str,
    &'static str,
    &'static [&'static str],
    (f32, f32),
);

const CARDS: &[Shot] = &[
    ("der-front", DER, &[], DEFAULT),
    ("der-back", DER, &["space"], DEFAULT),
    ("die-back", DIE, &["space"], DEFAULT),
    ("das-front", DAS, &[], DEFAULT),
    ("das-back", DAS, &["space"], DEFAULT),
    ("long-front", LONG, &[], SMALLEST),
    ("long-back", LONG, &["space"], SMALLEST),
    ("long-back-large", LONG, &["space"], DEFAULT),
    ("no-extras-back", NO_EXTRAS, &["space"], DEFAULT),
    ("no-article-back", NO_ARTICLE, &["space"], DEFAULT),
    ("confirm-front", DER, &["k"], DEFAULT),
    ("confirm-back", DIE, &["space", "k"], DEFAULT),
    ("confirm-small", LONG, &["space", "k"], SMALLEST),
    ("all-retired", DER, &["k", "enter"], DEFAULT),
    ("english-front", DER, &["space", "4"], DEFAULT),
    ("english-back", DER, &["space", "4", "space"], DEFAULT),
    ("english-die-back", DIE, &["space", "4", "space"], DEFAULT),
    ("english-hint-front", NOW, TO_ENGLISH, DEFAULT),
    ("english-hint-back", NOW, TO_ENGLISH_BACK, DEFAULT),
    (
        "english-crowd-front",
        CROWD,
        TO_ENGLISH_PAST_SEVEN,
        SMALLEST,
    ),
    ("english-long-front", LONG, &["space", "4"], SMALLEST),
    ("english-confirm", NOW, TO_ENGLISH_CONFIRM, SMALLEST),
];

fn main() {
    for &(name, word, keys, window_size) in CARDS {
        let words = words(&format!("{HEADER}{word}\n"));
        let tool = |dir: &Path| vocab(dir, words.clone(), &clock());
        screenshot(name, tool, window_size, |_| {}, keys);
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
    screenshot("save-error", tool, SMALLEST, break_saving, &["space", "3"]);

    let tool = |dir: &Path| {
        let missing = dir.join("translat-ed");
        tool_with(move || open_deck(&missing))
    };
    screenshot("no-word-list", tool, SMALLEST, |_| {}, &[]);
}

/// Each theme starts from an empty data folder.
fn screenshot(
    name: &str,
    tool: impl Fn(&Path) -> Tool,
    (width, height): (f32, f32),
    before_keys: impl Fn(&Path),
    keys: &[&str],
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
            window.render_frame(cx);
            for key in keys {
                window.press(key, cx);
            }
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
