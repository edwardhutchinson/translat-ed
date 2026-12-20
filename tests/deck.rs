use std::{cell::Cell, mem, rc::Rc};

use chrono::{DateTime, TimeDelta, Utc};
use rusqlite::Connection;
use tempfile::TempDir;
use translat_ed::{
    deck::{
        Deck,
        Grade::{self, Again, Easy, Good, Hard},
        SHAKY_LIMIT,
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

    fn next(&self) -> Option<&str> {
        self.deck.next_card().map(|word| word.id.as_str())
    }

    fn grade(&mut self, id: &str, grade: Grade) {
        self.deck.grade(id, grade).unwrap();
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
    assert_eq!(f.next(), Some("w0"));
    assert_eq!(f.next(), Some("w0"));

    f.grade("w0", Easy);
    assert_eq!(f.next(), Some("w1"));
}

#[test]
fn never_offers_a_word_without_english() {
    let mut words: Vec<_> = (0..2).map(word).collect();
    words[0].english = None;
    let mut f = Fixture::with_words(words);

    assert_eq!(f.next(), Some("w1"));
    f.deck.retire("w1").unwrap();
    assert_eq!(f.next(), None);
}

#[test]
fn due_reviews_come_before_new_words_longest_due_first() {
    let mut f = Fixture::new(4);
    f.grade("w0", Good); // due in 10 minutes
    f.grade("w1", Again); // due in 1 minute
    f.grade("w2", Easy); // due in days
    assert_eq!(f.next(), Some("w3"));

    f.wait(minutes(1));
    assert_eq!(f.next(), Some("w1"));
    f.wait(minutes(10));
    assert_eq!(f.next(), Some("w1"));
    f.grade("w1", Good);
    assert_eq!(f.next(), Some("w0"));
    f.grade("w0", Good);
    assert_eq!(f.next(), Some("w3"));

    f.wait(days(60));
    assert_ne!(f.next(), Some("w3"));
}

#[test]
fn ten_shaky_cards_hold_back_new_words() {
    assert_eq!(SHAKY_LIMIT, 10);
    let mut f = Fixture::new(12);
    for ix in 0..9 {
        f.grade(&format!("w{ix}"), if ix % 2 == 0 { Again } else { Hard });
    }
    assert_eq!(f.next(), Some("w9"));

    f.grade("w9", Hard);
    assert_ne!(f.next(), Some("w10"));

    f.grade("w9", Good);
    assert_eq!(f.next(), Some("w10"));
}

#[test]
fn hard_keeps_a_shaky_card_shaky_and_a_steady_card_steady() {
    let mut f = Fixture::new(12);
    for ix in 0..9 {
        f.grade(&format!("w{ix}"), Again);
    }

    f.grade("w9", Good);
    f.grade("w9", Hard);
    assert_eq!(f.next(), Some("w10"));

    f.grade("w9", Again);
    f.grade("w9", Hard);
    assert_ne!(f.next(), Some("w10"));

    f.grade("w9", Easy);
    assert_eq!(f.next(), Some("w10"));
}

#[test]
fn at_the_limit_shows_the_weakest_shaky_card_early() {
    let mut f = Fixture::new(13);
    f.grade("w10", Good); // weaker than the Hard cards by now, but not shaky
    f.wait(TimeDelta::seconds(30));
    // Equal strength, so the one seen longest ago is the weakest.
    for ix in [4, 0, 1, 2, 3, 5, 6, 7, 8, 9] {
        f.grade(&format!("w{ix}"), Hard);
        f.wait(TimeDelta::seconds(1));
    }
    assert_eq!(f.next(), Some("w4"));
    f.grade("w4", Hard);
    assert_eq!(f.next(), Some("w0"));
}

#[test]
fn with_no_new_words_shows_the_card_most_likely_to_be_forgotten_early() {
    let mut f = Fixture::new(3);
    f.grade("w2", Easy);
    f.wait(minutes(1));
    f.grade("w1", Good);
    f.grade("w0", Easy);
    f.wait(minutes(5));

    // Good leaves a weaker memory than Easy, so it fades first.
    assert_eq!(f.next(), Some("w1"));
    f.grade("w1", Easy);
    // Equal strength, so the one seen longest ago has faded most.
    assert_eq!(f.next(), Some("w2"));
}

#[test]
fn avoids_repeating_a_card_unless_it_is_the_only_one() {
    let mut f = Fixture::new(2);
    f.grade("w0", Again);
    f.wait(minutes(5));
    assert_eq!(f.next(), Some("w1"), "w0 is due but was just shown");

    f.restart();
    assert_eq!(f.next(), Some("w1"), "still true after a restart");

    f.deck.retire("w1").unwrap();
    assert_eq!(f.next(), Some("w0"));
    f.grade("w0", Good);
    assert_eq!(f.next(), Some("w0"));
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
    assert_eq!(f.next(), Some("w2"));
    assert!(f.deck.grade("w1", Good).is_err());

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
    assert_eq!(f.next(), Some("w10"));
}

#[test]
fn every_grade_survives_a_crash() {
    let mut f = Fixture::new(12);
    for ix in 0..10 {
        f.grade(&format!("w{ix}"), Hard);
        f.wait(TimeDelta::seconds(1));
    }
    let before = f.next().map(str::to_owned);

    // Skips the deck's clean-up, as a crash would.
    let fresh = open(&f.dir, &f.words, &f.clock).unwrap();
    mem::forget(mem::replace(&mut f.deck, fresh));

    assert_eq!(before.as_deref(), Some("w0"));
    assert_eq!(f.next(), before.as_deref());
    f.wait(minutes(5));
    assert_eq!(f.next(), Some("w0"), "due times are kept too");
}

#[test]
fn a_failed_save_changes_nothing() {
    let mut f = Fixture::new(2);
    f.database()
        .execute_batch(
            "CREATE TRIGGER broken BEFORE INSERT ON cards BEGIN SELECT RAISE(ABORT, 'full'); END",
        )
        .unwrap();

    assert!(f.deck.grade("w0", Again).is_err());
    assert_eq!(f.count("reviews"), 0);
    assert_eq!(f.count("cards"), 0);
    assert_eq!(f.next(), Some("w0"));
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
    assert_eq!(f.next(), Some("w11"), "missing cards don't count as shaky");
    assert!(f.deck.grade("w0", Good).is_err());
    f.grade("w11", Easy);

    f.words = all;
    f.restart();
    f.wait(minutes(1));
    assert_eq!(f.next(), Some("w0"));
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
    assert_eq!(version, 1);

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
    assert_eq!(f.next(), Some("w0"));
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
    assert_eq!(f.next(), Some("w0"));
}

/// Six weeks of mixed grades, checking each card against the ticket's rules.
#[test]
fn weeks_of_study_follow_the_rules() {
    #[derive(Clone, Copy, PartialEq)]
    enum Status {
        New,
        Shaky,
        Steady,
        Retired,
    }
    use Status::*;

    const WORDS: usize = 150;
    let mut f = Fixture::new(WORDS);
    let mut status = [New; WORDS];
    let mut due = [DateTime::<Utc>::MAX_UTC; WORDS];
    let mut last = None;
    let mut used = [0; 4];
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
            let id = f.next().expect("there is always a next card").to_owned();
            let ix: usize = id[1..].parse().unwrap();
            let others = || (0..WORDS).filter(|ix| Some(*ix) != last);

            assert_ne!(Some(ix), last, "repeated {id}");
            assert!(status[ix] != Retired, "{id} is retired");

            let earliest_due = others()
                .filter(|ix| status[*ix] != Retired && due[*ix] <= now)
                .map(|ix| due[ix])
                .min();
            let shaky = status.iter().filter(|status| **status == Shaky).count();
            let first_new = status.iter().position(|status| *status == New);
            let rule = if let Some(earliest) = earliest_due {
                assert_eq!(due[ix], earliest);
                0
            } else if shaky >= 10 {
                assert!(status[ix] == Shaky);
                2
            } else if let Some(first_new) = first_new {
                assert_eq!(ix, first_new);
                1
            } else {
                assert!(status[ix] != New);
                3
            };
            used[rule] += 1;
            last = Some(ix);

            if random(100) == 0 {
                f.deck.retire(&id).unwrap();
                status[ix] = Retired;
            } else {
                let pass = random(100) < pass_rate;
                let grade = match (pass, random(4)) {
                    (true, 0) => Easy,
                    (true, _) => Good,
                    (false, 0) => Hard,
                    (false, _) => Again,
                };
                f.grade(&id, grade);
                status[ix] = match grade {
                    Good | Easy => Steady,
                    Again => Shaky,
                    Hard if status[ix] == New => Shaky,
                    Hard => status[ix],
                };
                let millis = f
                    .database()
                    .query_row("SELECT due FROM cards WHERE word_id = ?1", [&id], |row| {
                        row.get(0)
                    })
                    .unwrap();
                due[ix] = DateTime::from_timestamp_millis(millis).unwrap();
                assert!(due[ix] > now);
            }
            f.wait(TimeDelta::seconds(5 + random(10) as i64));
        }
        f.clock.set(f.clock.get() + TimeDelta::hours(23));
    }
    println!("times each rule was used: {used:?}");
    assert!(used.iter().all(|count| *count > 0), "{used:?}");
}
