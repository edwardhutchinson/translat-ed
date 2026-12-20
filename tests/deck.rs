use std::{cell::Cell, mem, ops::Not, rc::Rc};

use chrono::{DateTime, TimeDelta, Utc};
use rusqlite::Connection;
use tempfile::TempDir;
use translat_ed::{
    deck::{
        Deck,
        Direction::{EnglishToGerman, GermanToEnglish},
        Grade::{self, Again, Easy, Good, Hard},
        SHAKY_LIMIT, UNLOCK_GAP,
    },
    words::Word,
};

/// A deck of made-up words `w0`, `w1`… in a temp folder, with a clock the test moves.
struct Fixture {
    dir: TempDir,
    clock: Rc<Cell<DateTime<Utc>>>,
    words: Vec<Word>,
    deck: Deck,
}

impl Fixture {
    fn new(words: usize) -> Self {
        Self::with_words((0..words).map(word).collect())
    }

    fn with_words(words: Vec<Word>) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let start = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let clock = Rc::new(Cell::new(start));
        let deck = open(&dir, &words, &clock).unwrap();
        Self {
            dir,
            clock,
            words,
            deck,
        }
    }

    fn wait(&self, time: TimeDelta) {
        self.clock.set(self.clock.get() + time);
    }

    /// The next card's word ID, with " en" after it when it asks for the German.
    fn next(&self) -> Option<String> {
        self.deck.next_card().map(|card| match card.direction {
            GermanToEnglish => card.word.id,
            EnglishToGerman => format!("{} en", card.word.id),
        })
    }

    /// Takes a card as `next` gives it.
    fn try_grade(&mut self, card: &str, grade: Grade) -> anyhow::Result<()> {
        match card.strip_suffix(" en") {
            Some(id) => self.deck.grade(id, EnglishToGerman, grade),
            None => self.deck.grade(card, GermanToEnglish, grade),
        }
    }

    fn grade(&mut self, card: &str, grade: Grade) {
        self.try_grade(card, grade).unwrap();
    }

    fn restart(&mut self) {
        self.deck = open(&self.dir, &self.words, &self.clock).unwrap();
    }

    fn database(&self) -> Connection {
        Connection::open(self.dir.path().join("progress.db")).unwrap()
    }

    fn count(&self, table: &str) -> i64 {
        self.database()
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .unwrap()
    }
}

fn open(dir: &TempDir, words: &[Word], clock: &Rc<Cell<DateTime<Utc>>>) -> anyhow::Result<Deck> {
    let clock = clock.clone();
    Deck::open(dir.path(), words.to_vec(), move || clock.get())
}

fn word(ix: usize) -> Word {
    Word {
        id: format!("w{ix}"),
        german: format!("Blorst{ix}"),
        gender: None,
        plural: None,
        english: Some(format!("fog {ix}")),
        example: None,
        example_english: None,
        rank: ix as u32 + 1,
    }
}

fn minutes(count: i64) -> TimeDelta {
    TimeDelta::minutes(count)
}

fn days(count: i64) -> TimeDelta {
    TimeDelta::days(count)
}

#[test]
fn starts_with_the_most_common_word_and_keeps_it_until_graded() {
    let mut f = Fixture::new(3);
    assert_eq!(f.next().as_deref(), Some("w0"));
    assert_eq!(f.next().as_deref(), Some("w0"));

    f.grade("w0", Easy);
    assert_eq!(f.next().as_deref(), Some("w1"));
}

#[test]
fn never_offers_a_word_without_english() {
    let mut words: Vec<_> = (0..2).map(word).collect();
    words[0].english = None;
    let mut f = Fixture::with_words(words);

    assert_eq!(f.next().as_deref(), Some("w1"));
    f.deck.retire("w1").unwrap();
    assert_eq!(f.next(), None);
}

#[test]
fn due_reviews_come_before_new_words_longest_due_first() {
    let mut f = Fixture::new(4);
    f.grade("w0", Good); // due in 10 minutes
    f.grade("w1", Again); // due in 1 minute
    f.grade("w2", Easy); // due in days
    assert_eq!(f.next().as_deref(), Some("w3"));

    f.wait(minutes(1));
    assert_eq!(f.next().as_deref(), Some("w1"));
    f.wait(minutes(10));
    assert_eq!(f.next().as_deref(), Some("w1"));
    f.grade("w1", Good);
    assert_eq!(f.next().as_deref(), Some("w0"));
    f.grade("w0", Good);
    assert_eq!(f.next().as_deref(), Some("w2 en"), "Easy unlocked it");
    f.grade("w2 en", Good);
    assert_eq!(f.next().as_deref(), Some("w3"));

    f.wait(days(60));
    assert_ne!(f.next().as_deref(), Some("w3"));
}

#[test]
fn ten_shaky_cards_hold_back_new_words() {
    assert_eq!(SHAKY_LIMIT, 10);
    let mut f = Fixture::new(12);
    for ix in 0..9 {
        f.grade(&format!("w{ix}"), if ix % 2 == 0 { Again } else { Hard });
    }
    assert_eq!(f.next().as_deref(), Some("w9"));

    f.grade("w9", Hard);
    assert_ne!(f.next().as_deref(), Some("w10"));

    f.grade("w9", Good);
    assert_eq!(f.next().as_deref(), Some("w10"));
}

#[test]
fn hard_keeps_a_shaky_card_shaky_and_a_steady_card_steady() {
    let mut f = Fixture::new(12);
    for ix in 0..9 {
        f.grade(&format!("w{ix}"), Again);
    }

    f.grade("w9", Good);
    f.grade("w9", Hard);
    assert_eq!(f.next().as_deref(), Some("w10"));

    f.grade("w9", Again);
    f.grade("w9", Hard);
    assert_ne!(f.next().as_deref(), Some("w10"));

    f.grade("w9", Easy);
    assert_eq!(f.next().as_deref(), Some("w10"));
}

#[test]
fn due_short_steps_come_before_other_due_reviews() {
    let mut f = Fixture::new(4);
    f.grade("w0", Easy);
    f.grade("w1", Easy);
    f.wait(days(30)); // w0 and w1 are long overdue
    f.grade("w2", Good); // due in 10 minutes
    f.grade("w0", Again); // due in 5 minutes
    assert_eq!(f.next().as_deref(), Some("w1"));

    f.wait(minutes(10));
    f.grade("w3", Easy);
    assert_eq!(f.next().as_deref(), Some("w0"), "relearning, due longest");
    f.grade("w0", Easy);
    assert_eq!(f.next().as_deref(), Some("w2"), "learning");
    f.grade("w2", Easy);
    assert_eq!(f.next().as_deref(), Some("w1"));
}

#[test]
fn at_the_limit_shows_the_shaky_card_seen_longest_ago() {
    let mut f = Fixture::new(13);
    f.grade("w10", Good); // seen first, but not shaky
    f.wait(TimeDelta::seconds(1));
    for ix in [4, 0, 1, 2, 3, 5, 6, 7, 8, 9] {
        // Again makes a weaker memory, which must not matter.
        f.grade(&format!("w{ix}"), if ix == 0 { Again } else { Hard });
        f.wait(TimeDelta::seconds(1));
    }
    assert_eq!(f.next().as_deref(), Some("w4"));
    f.grade("w4", Again);
    assert_eq!(f.next().as_deref(), Some("w0"));
}

#[test]
fn with_no_new_words_shows_the_card_seen_longest_ago() {
    let mut f = Fixture::new(3);
    for (id, grade) in [("w2", Good), ("w1", Good), ("w0", Again)] {
        f.grade(id, grade);
        f.wait(TimeDelta::seconds(1));
    }
    assert_eq!(f.next().as_deref(), Some("w2"));
    f.grade("w2", Good);
    assert_eq!(f.next().as_deref(), Some("w1"));
}

#[test]
fn ties_go_to_the_most_common_word() {
    let mut f = Fixture::new(4);
    for id in ["w3", "w2", "w1", "w0"] {
        f.grade(id, Good);
    }
    for _ in 0..5 {
        f.restart();
        assert_eq!(f.next().as_deref(), Some("w1"), "seen at the same time");
    }
    f.wait(minutes(10));
    assert_eq!(f.next().as_deref(), Some("w1"), "due at the same time");
}

#[test]
fn ten_failing_cards_take_turns() {
    for pace in [5, 10, 30, 60, 120] {
        let mut f = Fixture::new(20);
        for ix in 0..10 {
            f.grade(&format!("w{ix}"), Again);
            f.wait(TimeDelta::seconds(pace));
        }

        let mut last_turn = [None; 10];
        let mut turns = [0; 10];
        for turn in 0..200 {
            let id = f.next().unwrap().to_owned();
            let ix: usize = id[1..].parse().unwrap();
            assert!(ix < 10, "{id} is new");
            if let Some(last) = last_turn[ix].replace(turn) {
                assert!(turn - last > 5, "{id} on turns {last} and {turn}");
            }
            turns[ix] += 1;
            f.grade(&id, Again);
            f.wait(TimeDelta::seconds(pace));
        }
        assert_eq!(turns, [20; 10], "{pace} seconds per card");
    }
}

#[test]
fn a_forgotten_card_does_not_wait_for_the_backlog() {
    let mut f = Fixture::new(450);
    for _ in 0..2 {
        for ix in 0..450 {
            f.grade(&format!("w{ix}"), Good);
        }
    }
    f.wait(days(14));

    let forgotten = f.next().unwrap().to_owned();
    f.grade(&forgotten, Again); // due in 5 minutes
    for _ in 0..30 {
        f.wait(TimeDelta::seconds(10));
        let id = f.next().unwrap().to_owned();
        if id == forgotten {
            break;
        }
        f.grade(&id, Good);
    }
    assert_eq!(f.next().as_deref(), Some(forgotten.as_str()));
    let waited = f.clock.get() - DateTime::from_timestamp(1_800_000_000, 0).unwrap() - days(14);
    assert_eq!(waited, minutes(5));
}

#[test]
fn avoids_repeating_a_card_unless_it_is_the_only_one() {
    let mut f = Fixture::new(2);
    f.grade("w0", Again);
    f.wait(minutes(5));
    assert_eq!(
        f.next().as_deref(),
        Some("w1"),
        "w0 is due but was just shown"
    );

    f.restart();
    assert_eq!(
        f.next().as_deref(),
        Some("w1"),
        "still true after a restart"
    );

    f.deck.retire("w1").unwrap();
    assert_eq!(f.next().as_deref(), Some("w0"));
    f.grade("w0", Good);
    assert_eq!(f.next().as_deref(), Some("w0"));
}

#[test]
fn retired_words_never_come_back_and_none_means_all_retired() {
    let mut f = Fixture::new(3);
    f.deck.retire("w0").unwrap();
    f.grade("w1", Again);
    f.deck.retire("w1").unwrap();
    f.deck.retire("w1").unwrap();
    f.wait(days(400));
    f.restart();
    assert_eq!(f.next().as_deref(), Some("w2"));
    assert!(f.try_grade("w1", Good).is_err());

    f.deck.retire("w2").unwrap();
    assert_eq!(f.next(), None);
    f.restart();
    assert_eq!(f.next(), None);
}

#[test]
fn retired_cards_do_not_count_as_shaky() {
    let mut f = Fixture::new(12);
    for ix in 0..10 {
        f.grade(&format!("w{ix}"), Again);
    }
    f.deck.retire("w3").unwrap();
    assert_eq!(f.next().as_deref(), Some("w10"));
}

#[test]
fn every_grade_survives_a_crash() {
    let mut f = Fixture::new(12);
    for ix in 0..10 {
        f.grade(&format!("w{ix}"), Hard);
        f.wait(TimeDelta::seconds(1));
    }
    let before = f.next();

    // Skips the deck's clean-up, as a crash would.
    let fresh = open(&f.dir, &f.words, &f.clock).unwrap();
    mem::forget(mem::replace(&mut f.deck, fresh));

    assert_eq!(before.as_deref(), Some("w0"));
    assert_eq!(f.next(), before);
    f.wait(minutes(5));
    assert_eq!(f.next().as_deref(), Some("w0"), "due times are kept too");
}

#[test]
fn a_failed_save_changes_nothing() {
    let mut f = Fixture::new(2);
    f.database()
        .execute_batch(
            "CREATE TRIGGER broken BEFORE INSERT ON cards BEGIN SELECT RAISE(ABORT, 'full'); END",
        )
        .unwrap();

    assert!(f.try_grade("w0", Again).is_err());
    assert_eq!(f.count("reviews"), 0);
    assert_eq!(f.count("cards"), 0);
    assert_eq!(f.next().as_deref(), Some("w0"));
}

#[test]
fn keeps_progress_for_words_missing_from_the_list() {
    let mut f = Fixture::new(14);
    let all = f.words.clone();
    for ix in 0..10 {
        f.grade(&format!("w{ix}"), Again);
    }
    f.deck.retire("w10").unwrap();

    f.words.drain(..11);
    f.restart();
    assert_eq!(
        f.next().as_deref(),
        Some("w11"),
        "missing cards don't count as shaky"
    );
    assert!(f.try_grade("w0", Good).is_err());
    f.grade("w11", Easy);

    f.words = all;
    f.restart();
    f.wait(minutes(1));
    assert_eq!(f.next().as_deref(), Some("w0"));
    assert_eq!(f.count("cards"), 11);
    assert_eq!(f.count("retired"), 1);
}

#[test]
fn logs_each_review_with_the_state_before_it() {
    type Row = (String, i64, i64, Option<i64>, Option<f64>, Option<i64>);

    let mut f = Fixture::new(1);
    let start = f.clock.get().timestamp_millis();
    f.grade("w0", Again);
    f.wait(minutes(2));
    f.grade("w0", Good);

    let database = f.database();
    let rows: Vec<Row> = database
        .prepare(
            "SELECT word_id, reviewed_at, grade, due_before, stability_before, reps_before
             FROM reviews ORDER BY id",
        )
        .unwrap()
        .query_map([], |row| row.try_into())
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();

    assert_eq!(rows[0], ("w0".into(), start, 1, None, None, None));
    let (id, time, grade, due, stability, reps) = &rows[1];
    assert_eq!(
        (id.as_str(), *time, *grade, *due, *reps),
        ("w0", start + 120_000, 3, Some(start + 60_000), Some(1))
    );
    assert!(stability.unwrap() > 0.);
    assert_eq!(rows.len(), 2);
}

#[test]
fn refuses_a_database_from_a_newer_version() {
    let f = Fixture::new(1);
    let database = f.database();
    let version: i64 = database
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, 2);

    database.pragma_update(None, "user_version", 99).unwrap();
    assert!(open(&f.dir, &f.words, &f.clock).is_err());
}

#[test]
fn keeps_a_cards_strength_when_the_clock_goes_backwards() {
    let mut f = Fixture::new(1);
    let stability = |f: &Fixture| -> f64 {
        f.database()
            .query_row("SELECT stability FROM cards", [], |row| row.get(0))
            .unwrap()
    };
    f.grade("w0", Easy);
    let before = stability(&f);

    f.wait(days(-300));
    f.grade("w0", Good);
    assert!(stability(&f) >= before);
    assert_eq!(f.next().as_deref(), Some("w0 en"));
}

#[test]
fn copes_with_a_word_that_keeps_being_forgotten() {
    let mut f = Fixture::new(1);
    for _ in 0..80 {
        f.grade("w0", Again);
    }
    for grade in [Good, Again, Good, Hard, Easy] {
        f.grade("w0", grade);
    }
    f.restart();
    assert_eq!(f.next().as_deref(), Some("w0"));
}

/// Grades the German to English card Good each time it's due, until the English to German
/// card unlocks. Returns the gaps between reviews.
fn unlock(f: &mut Fixture, id: &str) -> Vec<TimeDelta> {
    let mut gaps = Vec::new();
    loop {
        f.grade(id, Good);
        let due = f.due(id, 1);
        let gap = due - f.clock.get();
        gaps.push(gap);
        if gap >= UNLOCK_GAP {
            return gaps;
        }
        assert!(
            f.next().unwrap().ends_with(" en").not(),
            "unlocked after a {gap} gap"
        );
        f.clock.set(due);
    }
}

impl Fixture {
    /// When a card is due. Direction 1 asks for the English, 2 for the German.
    fn due(&self, id: &str, direction: i64) -> DateTime<Utc> {
        let millis = self
            .database()
            .query_row(
                "SELECT due FROM cards WHERE word_id = ?1 AND direction = ?2",
                (id, direction),
                |row| row.get(0),
            )
            .unwrap();
        DateTime::from_timestamp_millis(millis).unwrap()
    }
}

#[test]
fn a_seven_day_gap_unlocks_english_to_german() {
    assert_eq!(UNLOCK_GAP, days(7));
    let mut f = Fixture::new(1);
    assert!(f.try_grade("w0 en", Good).is_err(), "still locked");

    let gaps = unlock(&mut f, "w0");
    assert!(gaps.len() > 2, "{gaps:?}");
    assert_eq!(f.next().as_deref(), Some("w0 en"));
    f.restart();
    assert_eq!(f.next().as_deref(), Some("w0 en"));
    assert_eq!(f.count("unlocked"), 1);
}

#[test]
fn english_to_german_has_its_own_schedule_and_stays_unlocked() {
    let mut f = Fixture::new(2);
    unlock(&mut f, "w0");
    let german_due = f.due("w0", 1);

    f.grade("w0 en", Again);
    f.wait(minutes(1));
    assert_eq!(f.next().as_deref(), Some("w1"), "not the same word twice");
    f.grade("w1", Good);
    assert_eq!(f.next().as_deref(), Some("w0 en"));
    f.grade("w0 en", Good);
    assert_eq!(
        f.due("w0", 1),
        german_due,
        "the other direction is untouched"
    );
    assert!(f.due("w0", 2) < german_due);

    f.clock.set(german_due);
    f.grade("w0", Again);
    f.restart();
    f.wait(days(1));
    f.grade("w1", Good);
    assert_eq!(f.next().as_deref(), Some("w0"), "relearning comes first");
    f.grade("w0", Good);
    assert_eq!(f.next().as_deref(), Some("w1"));
    f.grade("w1", Good);
    assert_eq!(
        f.next().as_deref(),
        Some("w0 en"),
        "still unlocked after Again"
    );
    assert_eq!(f.count("cards"), 3);
}

#[test]
fn a_newly_unlocked_card_comes_before_new_words() {
    let mut f = Fixture::new(4);
    f.grade("w0", Easy); // due in weeks, so it unlocks at once
    assert_eq!(
        f.next().as_deref(),
        Some("w1"),
        "never one direction straight after the other"
    );
    f.restart();
    assert_eq!(
        f.next().as_deref(),
        Some("w1"),
        "still true after a restart"
    );
    f.grade("w1", Easy);
    assert_eq!(f.next().as_deref(), Some("w0 en"));
    f.grade("w0 en", Good);
    assert_eq!(f.next().as_deref(), Some("w1 en"));
    f.grade("w1 en", Good);
    assert_eq!(f.next().as_deref(), Some("w2"));
}

#[test]
fn unlocked_cards_wait_and_count_under_the_shaky_limit() {
    let mut f = Fixture::new(13);
    f.grade("w12", Easy);
    for ix in 0..9 {
        f.grade(&format!("w{ix}"), Again);
    }
    assert_eq!(f.next().as_deref(), Some("w12 en"));
    f.grade("w12 en", Again);
    assert_ne!(f.next().as_deref(), Some("w9"), "10 shaky cards");

    f.grade("w12 en", Good);
    f.grade("w10", Easy);
    f.grade("w11", Again);
    let next = f.next().unwrap();
    assert!(next != "w10 en" && next != "w9", "{next}");
    f.grade("w11", Good);
    assert_eq!(f.next().as_deref(), Some("w10 en"));
}

#[test]
fn retiring_a_word_retires_both_directions() {
    let mut f = Fixture::new(2);
    f.grade("w0", Easy);
    f.grade("w1", Again);
    f.deck.retire("w0").unwrap();
    f.wait(days(400));
    f.restart();
    for _ in 0..3 {
        assert_eq!(f.next().as_deref(), Some("w1"));
        f.grade("w1", Good);
    }
    assert!(f.try_grade("w0", Good).is_err());
    assert!(f.try_grade("w0 en", Good).is_err());
    f.deck.retire("w1").unwrap();
    assert_eq!(f.next(), None);
}

#[test]
fn a_shared_english_names_the_other_german_words() {
    let made_up = [
        ("w0", "Blorst", " Now "),
        ("w1", "Quend", "now"),
        ("w2", "Blorst", "now"), // listed twice with the same German
        ("w3", "Frimm", "NOW"),
        ("w4", "blorst", "now"), // differs from the answer only in case
        ("w5", "Quend", "now"),
        ("w6", "Zarp", "now, at present"),
        ("w7", "Mulv", "fog"),
    ];
    let words = made_up
        .iter()
        .enumerate()
        .map(|(ix, (id, german, english))| Word {
            id: id.to_string(),
            german: german.to_string(),
            english: Some(english.to_string()),
            ..word(ix)
        })
        .collect();
    let mut f = Fixture::with_words(words);
    f.deck.retire("w3").unwrap();
    f.grade("w0", Easy);
    f.grade("w7", Easy);

    let card = f.deck.next_card().unwrap();
    assert_eq!(
        (card.word.id.as_str(), card.direction),
        ("w0", EnglishToGerman)
    );
    assert_eq!(
        card.same_english,
        ["Quend", "Frimm"],
        "retired words still count"
    );
    f.grade("w0 en", Good);
    f.deck.retire("w1").unwrap();
    f.deck.retire("w2").unwrap();
    f.deck.retire("w4").unwrap();
    f.deck.retire("w5").unwrap();
    for id in ["w7", "w6"] {
        let card = f.deck.next_card().unwrap();
        assert_eq!(card.word.id, id);
        assert!(card.same_english.is_empty(), "{id}");
        f.grade(&f.next().unwrap(), Good);
    }
}

/// The first schema, as it shipped. Never change it to match current code.
const VERSION_1: &str = "
CREATE TABLE cards (
    word_id TEXT PRIMARY KEY,
    due INTEGER NOT NULL,
    last_review INTEGER NOT NULL,
    stability REAL NOT NULL,
    difficulty REAL NOT NULL,
    reps INTEGER NOT NULL,
    lapses INTEGER NOT NULL,
    phase INTEGER NOT NULL,
    shaky INTEGER NOT NULL
) STRICT;
CREATE TABLE reviews (
    id INTEGER PRIMARY KEY,
    word_id TEXT NOT NULL,
    reviewed_at INTEGER NOT NULL,
    grade INTEGER NOT NULL,
    due_before INTEGER,
    last_review_before INTEGER,
    stability_before REAL,
    difficulty_before REAL,
    reps_before INTEGER,
    lapses_before INTEGER,
    phase_before INTEGER,
    shaky_before INTEGER
) STRICT;
CREATE TABLE retired (
    word_id TEXT PRIMARY KEY,
    retired_at INTEGER NOT NULL
) STRICT;
PRAGMA user_version = 1;
";

/// Version 1 progress for words `w0`… Times are in days from `start`.
///
/// w0 is 8 days apart now. w1 was 10 days apart before an Again. w2 was never 7 days apart.
/// w3 is retired, w4 is in a short step and w5 is new. `gone` is no longer in the list.
fn version_1_progress(start: DateTime<Utc>) -> String {
    let at = |days: f64| start.timestamp_millis() + (days * 86_400_000.) as i64;
    let card = |id, due, last, stability, phase, shaky| {
        format!(
            "INSERT INTO cards VALUES ('{id}', {}, {}, {stability}, 5.1, 4, 1, {phase}, {shaky});",
            at(due),
            at(last)
        )
    };
    let first_review = |ix, id, time, grade| {
        format!(
            "INSERT INTO reviews VALUES ({ix}, '{id}', {}, {grade},
                NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL);",
            at(time)
        )
    };
    let review = |ix, id, time, grade, due, last| {
        format!(
            "INSERT INTO reviews VALUES ({ix}, '{id}', {}, {grade}, {}, {}, 9.7, 5.2, 4, 0, 2, 0);",
            at(time),
            at(due),
            at(last)
        )
    };
    [
        VERSION_1.to_owned(),
        card("w0", 9., 1., 8.5, 2, 0),
        card("w1", 20.01, 20., 0.4, 3, 1),
        card("w2", 26.99, 20., 6.2, 2, 0),
        card("w4", 20.02, 20.003, 0.2, 1, 1),
        card("gone", 30., 29., 1.5, 2, 0),
        first_review(1, "w0", 1., 3),
        review(2, "w1", 10., 3, 10., 0.),
        review(3, "w1", 20., 1, 20., 10.),
        review(4, "w2", 20., 3, 20., 14.),
        first_review(5, "w4", 20.003, 2),
        format!("INSERT INTO retired VALUES ('w3', {});", at(0.5)),
    ]
    .join("\n")
}

/// Every row of a table, as text, in a fixed order.
fn rows(database: &Connection, query: &str) -> Vec<String> {
    let mut query = database.prepare(query).unwrap();
    let columns = query.column_count();
    query
        .query_map([], |row| {
            Ok((0..columns)
                .map(|ix| format!("{:?}", row.get::<_, rusqlite::types::Value>(ix).unwrap()))
                .collect::<Vec<_>>()
                .join(" "))
        })
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

#[test]
fn upgrades_version_1_progress_losing_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let start = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let path = dir.path().join("progress.db");
    let old = Connection::open(&path).unwrap();
    old.execute_batch(&version_1_progress(start)).unwrap();
    let cards = rows(&old, "SELECT * FROM cards ORDER BY word_id");
    let reviews = rows(&old, "SELECT * FROM reviews ORDER BY id");
    let retired = rows(&old, "SELECT * FROM retired");
    drop(old);

    let clock = Rc::new(Cell::new(start + days(21)));
    let words: Vec<_> = (0..6).map(word).collect();
    let mut f = Fixture {
        deck: open(&dir, &words, &clock).unwrap(),
        dir,
        clock,
        words,
    };

    let database = f.database();
    let version: i64 = database
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, 2);
    assert_eq!(
        rows(
            &database,
            "SELECT word_id, due, last_review, stability, difficulty, reps, lapses, phase, shaky
             FROM cards WHERE direction = 1 ORDER BY word_id"
        ),
        cards
    );
    assert_eq!(f.count("cards"), 5);
    assert_eq!(
        rows(
            &database,
            "SELECT id, word_id, reviewed_at, grade, due_before, last_review_before,
                    stability_before, difficulty_before, reps_before, lapses_before,
                    phase_before, shaky_before
             FROM reviews WHERE direction = 1 ORDER BY id"
        ),
        reviews
    );
    assert_eq!(f.count("reviews"), 5);
    assert_eq!(rows(&database, "SELECT * FROM retired"), retired);
    assert_eq!(
        rows(&database, "SELECT word_id FROM unlocked ORDER BY word_id"),
        ["Text(\"w0\")", "Text(\"w1\")"]
    );

    // w4 was graded last, so w1 comes first. w0 is overdue.
    for id in ["w1", "w4", "w0"] {
        assert_eq!(f.next().as_deref(), Some(id));
        f.grade(id, Good);
    }
    for id in ["w1 en", "w0 en", "w5"] {
        assert_eq!(
            f.next().as_deref(),
            Some(id),
            "unlocked cards come before new words"
        );
        f.grade(id, Good);
    }
    assert!(f.try_grade("w2 en", Good).is_err(), "w2 never had 7 days");
    assert!(f.try_grade("w3", Good).is_err(), "w3 is still retired");
}

#[test]
fn a_failed_upgrade_leaves_version_1_alone() {
    let f = Fixture::new(1);
    let start = f.clock.get();
    let path = f.dir.path().join("progress.db");
    std::fs::remove_file(&path).unwrap();
    let old = Connection::open(&path).unwrap();
    old.execute_batch(&version_1_progress(start)).unwrap();
    // Makes the upgrade fail part way, after it has changed the cards table.
    old.execute_batch("CREATE TABLE unlocked (anything TEXT)")
        .unwrap();
    let before = rows(&old, "SELECT * FROM cards ORDER BY word_id");
    drop(old);

    assert!(open(&f.dir, &f.words, &f.clock).is_err());
    let database = f.database();
    let version: i64 = database
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, 1);
    assert_eq!(
        rows(&database, "SELECT * FROM cards ORDER BY word_id"),
        before
    );
    assert_eq!(f.count("reviews"), 5);
}

/// Six weeks of mixed grades, checking each card against the ticket's rules.
#[test]
fn weeks_of_study_follow_the_rules() {
    #[derive(Clone, Copy, PartialEq)]
    enum Status {
        New,
        Shaky,
        Steady,
    }
    use Status::*;

    const WORDS: usize = 150;
    // Card `2 * word` asks for the English, and `2 * word + 1` for the German.
    const CARDS: usize = WORDS * 2;
    let mut f = Fixture::new(WORDS);
    let mut status = [New; CARDS];
    let mut due = [DateTime::<Utc>::MAX_UTC; CARDS];
    let mut seen = [DateTime::<Utc>::MAX_UTC; CARDS];
    let mut short_step = [false; CARDS];
    let mut unlocked = [false; WORDS];
    let mut retired = [false; WORDS];
    let mut last: Option<usize> = None;
    let mut used = [0; 4];
    let mut directions = [0; 2];
    let mut seed = 7_u64;
    let mut random = |below: u64| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) % below
    };

    for day in 0..42 {
        f.restart();
        // Every fourth day goes badly.
        let pass_rate = if day % 4 == 3 { 15 } else { 75 };
        for _ in 0..80 {
            let now = f.clock.get();
            let name = f.next().expect("there is always a next card");
            let ix: usize = name
                .trim_start_matches('w')
                .trim_end_matches(" en")
                .parse()
                .unwrap();
            let card = 2 * ix + usize::from(name.ends_with(" en"));

            let active: Vec<usize> = (0..CARDS)
                .filter(|card| !retired[card / 2] && (card % 2 == 0 || unlocked[card / 2]))
                .collect();
            let shaky = active.iter().filter(|card| status[**card] == Shaky).count();
            let pick = |allowed: &dyn Fn(usize) -> bool| {
                let cards = || active.iter().copied().filter(|card| allowed(*card));
                let next_due = cards()
                    .filter(|card| due[*card] <= now)
                    .min_by_key(|card| (!short_step[*card], due[*card]));
                let first_new = cards()
                    .find(|card| status[*card] == New && card % 2 == 1)
                    .or_else(|| cards().find(|card| status[*card] == New));
                let seen_longest_ago = |shaky_only: bool| {
                    cards()
                        .filter(|card| status[*card] != New)
                        .filter(|card| status[*card] == Shaky || !shaky_only)
                        .min_by_key(|card| seen[*card])
                };
                if next_due.is_some() {
                    Some((0, next_due))
                } else if shaky < 10 && first_new.is_some() {
                    Some((1, first_new))
                } else if shaky >= 10 && seen_longest_ago(true).is_some() {
                    Some((2, seen_longest_ago(true)))
                } else {
                    seen_longest_ago(false).map(|card| (3, Some(card)))
                }
            };
            let (rule, expected) = pick(&|card| last.is_none_or(|last| card / 2 != last / 2))
                .or_else(|| pick(&|card| Some(card) != last))
                .unwrap_or((3, active.first().copied()));
            assert_eq!(Some(card), expected, "{name}, rule {}", rule + 1);
            used[rule] += 1;
            directions[card % 2] += 1;
            last = Some(card);

            if random(100) == 0 {
                f.deck.retire(&format!("w{ix}")).unwrap();
                retired[ix] = true;
            } else {
                let pass = random(100) < pass_rate;
                let grade = match (pass, random(4)) {
                    (true, 0) => Easy,
                    (true, _) => Good,
                    (false, 0) => Hard,
                    (false, _) => Again,
                };
                f.grade(&name, grade);
                status[card] = match grade {
                    Good | Easy => Steady,
                    Again => Shaky,
                    Hard if status[card] == New => Shaky,
                    Hard => status[card],
                };
                let (millis, phase): (i64, i64) = f
                    .database()
                    .query_row(
                        "SELECT due, phase FROM cards WHERE word_id = ?1 AND direction = ?2",
                        (format!("w{ix}"), card as i64 % 2 + 1),
                        |row| row.try_into(),
                    )
                    .unwrap();
                due[card] = DateTime::from_timestamp_millis(millis).unwrap();
                short_step[card] = phase != 2;
                seen[card] = now;
                assert!(due[card] > now);
                if card.is_multiple_of(2) && due[card] - now >= UNLOCK_GAP {
                    unlocked[ix] = true;
                }
            }
            f.wait(TimeDelta::seconds(5 + random(10) as i64));
        }
        f.clock.set(f.clock.get() + TimeDelta::hours(23));
    }
    println!("times each rule was used: {used:?}, cards each way: {directions:?}");
    assert!(used.iter().all(|count| *count > 0), "{used:?}");
    assert!(directions[1] > 100, "{directions:?}");
}
