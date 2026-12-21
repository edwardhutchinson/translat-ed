use anyhow::anyhow;
use translat_ed::{
    translate::pane::{Output, Pane},
    translator::{Direction, Language, Translation},
};

fn de_en() -> Direction {
    Direction::new(Language::german(), Language::english())
}

#[test]
fn english_goes_to_german_and_everything_else_to_english() {
    assert_eq!(Direction::for_text_in(Language::german()), de_en());
    assert_eq!(
        Direction::for_text_in(Language::english()),
        de_en().swapped()
    );
    assert_eq!(
        Direction::for_text_in(Language::new("fr")),
        Direction::new(Language::new("fr"), Language::english())
    );
}

#[test]
fn directions_read_like_de_to_en() {
    assert_eq!(de_en().to_string(), "DE → EN");
    assert_eq!(de_en().swapped().to_string(), "EN → DE");
}

fn translation(text: &str) -> Translation {
    Translation {
        text: text.into(),
        from: Language::german(),
        to: Language::english(),
    }
}

#[test]
fn blank_text_does_nothing() {
    let mut pane = Pane::default();
    assert_eq!(pane.start("  \n", None), None);
    assert_eq!(pane.output(), &Output::Empty);
}

#[test]
fn shows_translating_then_the_result() {
    let mut pane = Pane::default();
    let job = pane.start("Hund", None).unwrap();
    assert_eq!((job.text.as_str(), job.direction), ("Hund", None));
    assert_eq!(pane.output(), &Output::Translating);
    pane.finish(job.id, Ok(translation("dog")));
    assert_eq!(pane.output(), &Output::Done(translation("dog")));
}

#[test]
fn shows_only_the_latest_result() {
    let mut pane = Pane::default();
    let old = pane.start("Hund", None).unwrap();
    let new = pane.start("Katze", None).unwrap();
    pane.finish(new.id, Ok(translation("cat")));
    pane.finish(old.id, Ok(translation("dog")));
    assert_eq!(pane.output(), &Output::Done(translation("cat")));
}

#[test]
fn swap_reruns_the_other_way() {
    let mut pane = Pane::default();
    assert_eq!(pane.swap("Hund"), None, "nothing to swap yet");
    let job = pane.start("Hund", None).unwrap();
    pane.finish(job.id, Ok(translation("dog")));
    let swapped = pane.swap("Hund").unwrap();
    assert_eq!(swapped.direction, Some(de_en().swapped()));
    assert_eq!(pane.output(), &Output::Translating);
}

#[test]
fn errors_show_with_their_cause() {
    let mut pane = Pane::default();
    let job = pane.start("Hund", None).unwrap();
    pane.finish(
        job.id,
        Err(anyhow!("offline").context("Translation failed")),
    );
    assert_eq!(
        pane.output(),
        &Output::Failed("Translation failed: offline".into())
    );
}
