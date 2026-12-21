//! Runs Apple's real translator and text reader. Translation skips when the language packs aren't installed.
//!
//! Apple's translator waits on the main thread, so this runs there and keeps its run loop going,
//! as the app does.
use std::{ffi::c_void, sync::mpsc, thread};

use translat_ed::{
    ocr::{AppleOcr, Ocr, reflow},
    translator::{
        Language, Translator,
        apple::{AppleTranslator, NotInstalled, detect},
    },
};

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFRunLoopDefaultMode: *const c_void;
    fn CFRunLoopRunInMode(mode: *const c_void, seconds: f64, return_after_source: u8) -> i32;
}

fn main() {
    detects_languages();
    translates_a_short_german_sentence();
    reads_german_in_an_image();
    reads_wrapped_paragraphs_and_english();
    finds_no_text_in_a_blank_image();
}

fn reads_german_in_an_image() {
    let image = include_bytes!("fixtures/german.png");
    let text = AppleOcr.read(image).unwrap();
    assert_eq!(
        text,
        "Der Blorf schläft unter dem Tisch.\nDie Katze trinkt warme Milch."
    );
    println!("reads_german_in_an_image ... ok");
}

fn reads_wrapped_paragraphs_and_english() {
    let image = include_bytes!("fixtures/wrapped.png");
    let text = AppleOcr.read(image).unwrap();
    assert_eq!(
        text,
        "Die neuen Maß-\nnahmen gegen den Blorf\nwirken schon gut.\n\n\
         Der zweite Absatz ist kurz.\n\nSign in to read more."
    );
    assert_eq!(
        reflow(&text),
        "Die neuen Maßnahmen gegen den Blorf wirken schon gut.\n\n\
         Der zweite Absatz ist kurz.\n\nSign in to read more."
    );
    println!("reads_wrapped_paragraphs_and_english ... ok");
}

fn finds_no_text_in_a_blank_image() {
    let image = include_bytes!("fixtures/blank.png");
    assert_eq!(AppleOcr.read(image).unwrap(), "");
    println!("finds_no_text_in_a_blank_image ... ok");
}

fn detects_languages() {
    for (text, expected) in [
        ("Der Hund schläft unter dem Tisch.", "de"),
        ("Hund", "de"),
        ("Brot", "de"),
        ("Kind", "de"),
        ("I love my Hund", "en"),
        ("Bonjour tout le monde", "fr"),
    ] {
        let language = detect(text)
            .unwrap()
            .map(|language| language.code().to_owned());
        assert_eq!(language.as_deref(), Some(expected), "{text}");
    }
    println!("detects_languages ... ok");
}

fn translates_a_short_german_sentence() {
    let result =
        on_another_thread(|| AppleTranslator.translate("Der Hund schläft unter dem Tisch.", None));
    let translation = match result {
        Err(error) if error.is::<NotInstalled>() => {
            println!("translates_a_short_german_sentence ... skipped: {error}");
            return;
        }
        result => result.unwrap(),
    };
    assert_eq!(translation.from, Language::german());
    assert_eq!(translation.to, Language::english());
    let text = translation.text.to_lowercase();
    assert!(text.contains("dog") && text.contains("table"), "{text}");
    println!(
        "translates_a_short_german_sentence ... ok: {}",
        translation.text
    );
}

fn on_another_thread<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    let (send, receive) = mpsc::channel();
    thread::spawn(move || send.send(work()).unwrap());
    for _ in 0..600 {
        if let Ok(result) = receive.try_recv() {
            return result;
        }
        unsafe { CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.1, 0) };
    }
    panic!("no answer after a minute");
}
