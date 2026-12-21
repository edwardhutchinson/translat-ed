use anyhow::anyhow;
use translat_ed::{
    translate::pane::{Output, Pane},
    translator::{Direction, Language, Translation, pick_language},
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
    assert_eq!(pane.swap(), None, "nothing to swap yet");
    let job = pane.start("Hund", None).unwrap();
    pane.finish(job.id, Ok(translation("dog")));
    let swapped = pane.swap().unwrap();
    assert_eq!(swapped.text, "Hund");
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

fn guesses(pairs: &[(&str, f64)]) -> Vec<(String, f64)> {
    pairs.iter().map(|&(code, p)| (code.into(), p)).collect()
}

fn pick(any: &[(&str, f64)], german_or_english: &[(&str, f64)]) -> Option<String> {
    pick_language(&guesses(any), &guesses(german_or_english)).map(|l| l.code().to_owned())
}

#[test]
fn short_text_leans_to_german_unless_clearly_english() {
    // As Apple guesses for "Hund", "Kind", "I love my Hund" and "dog".
    let hund = pick(&[("sv", 0.26), ("da", 0.21)], &[("de", 0.95), ("en", 0.05)]);
    assert_eq!(hund.as_deref(), Some("de"));
    let kind = pick(&[("nl", 0.48), ("en", 0.24)], &[("en", 0.59), ("de", 0.41)]);
    assert_eq!(kind.as_deref(), Some("de"));
    let mixed = pick(&[("nb", 0.25), ("en", 0.22)], &[("en", 0.78), ("de", 0.22)]);
    assert_eq!(mixed.as_deref(), Some("en"));
    let dog = pick(&[("da", 0.44), ("en", 0.09)], &[("en", 0.95), ("de", 0.05)]);
    assert_eq!(dog.as_deref(), Some("en"));
}

#[test]
fn clear_other_languages_keep_their_language() {
    let french = pick(&[("fr", 1.0)], &[("en", 0.67), ("de", 0.33)]);
    assert_eq!(french.as_deref(), Some("fr"));
}

#[test]
fn no_guesses_means_unknown() {
    assert_eq!(pick(&[], &[]), None);
}

#[test]
fn read_text_translates_german_to_english() {
    let mut pane = Pane::default();
    let id = pane.start_reading();
    assert_eq!(pane.output(), &Output::Reading);
    let job = pane
        .finish_reading(id, Ok("Der Hund.\n".to_owned()))
        .unwrap();
    assert_eq!(job.text, "Der Hund.");
    assert_eq!(job.direction, Some(de_en()));
    assert_eq!(pane.output(), &Output::Translating);
}

#[test]
fn an_image_with_no_text_says_so() {
    let mut pane = Pane::default();
    let id = pane.start_reading();
    assert_eq!(pane.finish_reading(id, Ok(" \n".to_owned())), None);
    assert_eq!(
        pane.output(),
        &Output::Failed("No text found in the image.".to_owned())
    );
}

#[test]
fn reading_errors_show_inline() {
    let mut pane = Pane::default();
    let id = pane.start_reading();
    assert_eq!(pane.finish_reading(id, Err(anyhow!("bad image"))), None);
    assert_eq!(pane.output(), &Output::Failed("bad image".to_owned()));
}

#[test]
fn a_newer_request_wins_over_reading() {
    let mut pane = Pane::default();
    let id = pane.start_reading();
    let typed = pane.start("Katze", None).unwrap();
    assert_eq!(pane.finish_reading(id, Ok("Hund".to_owned())), None);
    pane.finish(typed.id, Ok(translation("cat")));
    assert_eq!(pane.output(), &Output::Done(translation("cat")));
}

#[test]
fn read_text_is_reflowed_into_paragraphs() {
    let mut pane = Pane::default();
    let id = pane.start_reading();
    let job = pane
        .finish_reading(id, Ok("Die Maß-\nnahmen wirken.".to_owned()))
        .unwrap();
    assert_eq!(job.text, "Die Maßnahmen wirken.");
}
