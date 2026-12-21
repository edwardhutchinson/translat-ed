//! Runs Apple's real translator. Skips when the language packs aren't installed.
//!
//! Apple's translator waits on the main thread, so this runs there and keeps its run loop going,
//! as the app does.
use std::{ffi::c_void, sync::mpsc, thread};

use translat_ed::{
    bridge,
    translator::{
        Language, Translator,
        apple::{AppleTranslator, NotInstalled},
    },
};

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFRunLoopDefaultMode: *const c_void;
    fn CFRunLoopRunInMode(mode: *const c_void, seconds: f64, return_after_source: u8) -> i32;
}

fn main() {
    detects_german();
    translates_a_short_german_sentence();
}

fn detects_german() {
    let language = bridge::detect_language("Der Hund schläft unter dem Tisch.").unwrap();
    assert_eq!(language.as_deref(), Some("de"));
    println!("detects_german ... ok");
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
