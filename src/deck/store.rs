//! Progress saved in SQLite. Times are Unix milliseconds.
use std::{collections::HashMap, path::Path};

use anyhow::{Context, Result, bail};
use chrono::{DateTime, Utc};
use rusqlite::{
    Connection, OptionalExtension, ToSql, params,
    types::{Assign, FromSql, FromSqlError, FromSqlResult, Type, ValueRef},
};

use super::{
    Card, Direction, Grade, Progress,
    memory::{Memory, Phase},
};

/// Each one takes the database to the next version. Saved progress depends on them, so add new
/// ones and never change the old.
const MIGRATIONS: [&str; 2] = [VERSION_1, VERSION_2];

/// The `_before` columns are empty for a card's first review.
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
";

/// Adds the English to German direction. Earlier progress is all German to English, which is 1.
/// Unlocks words as `Deck::grade` would have: a pass at least 7 days (604800000 ms) after the
/// previous review. That must match `UNLOCK_GAP`.
const VERSION_2: &str = "
ALTER TABLE reviews ADD COLUMN direction INTEGER NOT NULL DEFAULT 1;
ALTER TABLE cards RENAME TO old_cards;
CREATE TABLE cards (
    word_id TEXT NOT NULL,
    direction INTEGER NOT NULL,
    due INTEGER NOT NULL,
    last_review INTEGER NOT NULL,
    stability REAL NOT NULL,
    difficulty REAL NOT NULL,
    reps INTEGER NOT NULL,
    lapses INTEGER NOT NULL,
    phase INTEGER NOT NULL,
    shaky INTEGER NOT NULL,
    PRIMARY KEY (word_id, direction)
) STRICT;
INSERT INTO cards
    SELECT word_id, 1, due, last_review, stability, difficulty, reps, lapses, phase, shaky
    FROM old_cards;
DROP TABLE old_cards;
CREATE TABLE unlocked (
    word_id TEXT PRIMARY KEY
) STRICT;
INSERT INTO unlocked
    SELECT DISTINCT word_id FROM reviews
    WHERE grade >= 2
        AND reviewed_at - last_review_before >= 604800000
        AND word_id NOT IN (SELECT word_id FROM retired);
";

pub struct Review<'a> {
    pub word_id: &'a str,
    pub direction: Direction,
    pub grade: Grade,
    pub now: DateTime<Utc>,
    pub before: Option<&'a Card>,
    pub after: &'a Card,
    /// The word's English to German card may be shown from now on.
    pub unlocks: bool,
}

pub struct Store(Connection);

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        Self::connect(path).with_context(|| format!("Can't open progress at {}", path.display()))
    }

    fn connect(path: &Path) -> Result<Self> {
        let mut connection = Connection::open(path)?;
        let transaction = connection.transaction()?;
        let version: i64 =
            transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;
        let newest = MIGRATIONS.len() as i64;
        if !(0..=newest).contains(&version) {
            bail!("It has version {version}, but this app needs {newest}");
        }
        if version < newest {
            for migration in &MIGRATIONS[version as usize..] {
                transaction.execute_batch(migration)?;
            }
            transaction.pragma_update(None, "user_version", newest)?;
        }
        transaction.commit()?;
        Ok(Self(connection))
    }

    pub fn progress(&self) -> Result<HashMap<String, Progress>> {
        let mut words = HashMap::<String, Progress>::new();

        let mut query = self.0.prepare(
            "SELECT word_id, direction, due, last_review, stability, difficulty, reps, lapses,
                    phase, shaky
             FROM cards",
        )?;
        let mut rows = query.query([])?;
        while let Some(row) = rows.next()? {
            let card = Card {
                memory: Memory {
                    due: time(row, 2)?,
                    last_review: time(row, 3)?,
                    stability: row.get(4)?,
                    difficulty: row.get(5)?,
                    reps: row.get(6)?,
                    lapses: row.get(7)?,
                    phase: row.get(8)?,
                },
                shaky: row.get(9)?,
            };
            *words.entry(row.get(0)?).or_default().card(row.get(1)?) = Some(card);
        }
        for id in self.word_ids("SELECT word_id FROM unlocked")? {
            words.entry(id).or_default().unlocked = true;
        }
        for id in self.word_ids("SELECT word_id FROM retired")? {
            words.entry(id).or_default().retired = true;
        }
        Ok(words)
    }

    fn word_ids(&self, query: &str) -> Result<Vec<String>> {
        let mut query = self.0.prepare(query)?;
        let ids = query.query_map([], |row| row.get(0))?;
        Ok(ids.collect::<Result<_, _>>()?)
    }

    pub fn last_graded(&self) -> Result<Option<(String, Direction)>> {
        Ok(self
            .0
            .query_row(
                "SELECT word_id, direction FROM reviews ORDER BY id DESC LIMIT 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?)
    }

    /// Saves the card, the review and any unlock together, or none of them.
    pub fn save_grade(&mut self, review: &Review) -> Result<()> {
        let transaction = self.0.transaction()?;
        let memory = review.before.map(|card| &card.memory);
        transaction.execute(
            "INSERT INTO reviews (
                word_id, direction, reviewed_at, grade, due_before, last_review_before,
                stability_before, difficulty_before, reps_before, lapses_before, phase_before,
                shaky_before
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                review.word_id,
                review.direction,
                review.now.timestamp_millis(),
                review.grade,
                memory.map(|memory| memory.due.timestamp_millis()),
                memory.map(|memory| memory.last_review.timestamp_millis()),
                memory.map(|memory| memory.stability),
                memory.map(|memory| memory.difficulty),
                memory.map(|memory| memory.reps),
                memory.map(|memory| memory.lapses),
                memory.map(|memory| memory.phase),
                review.before.map(|card| card.shaky),
            ],
        )?;
        let after = review.after;
        transaction.execute(
            "INSERT OR REPLACE INTO cards (
                word_id, direction, due, last_review, stability, difficulty, reps, lapses, phase,
                shaky
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                review.word_id,
                review.direction,
                after.memory.due.timestamp_millis(),
                after.memory.last_review.timestamp_millis(),
                after.memory.stability,
                after.memory.difficulty,
                after.memory.reps,
                after.memory.lapses,
                after.memory.phase,
                after.shaky,
            ],
        )?;
        if review.unlocks {
            transaction.execute(
                "INSERT OR IGNORE INTO unlocked (word_id) VALUES (?1)",
                [review.word_id],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn save_retired(&self, word_id: &str, now: DateTime<Utc>) -> Result<()> {
        self.0.execute(
            "INSERT OR IGNORE INTO retired (word_id, retired_at) VALUES (?1, ?2)",
            params![word_id, now.timestamp_millis()],
        )?;
        Ok(())
    }
}

impl ToSql for Grade {
    fn to_sql(&self, slot: Assign) -> rusqlite::Result<()> {
        slot.assign_int(*self as i64)
    }
}

impl ToSql for Direction {
    fn to_sql(&self, slot: Assign) -> rusqlite::Result<()> {
        slot.assign_int(*self as i64)
    }
}

impl FromSql for Direction {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let number = value.as_i64()?;
        Direction::ALL
            .into_iter()
            .find(|direction| *direction as i64 == number)
            .ok_or(FromSqlError::OutOfRange(number))
    }
}

impl ToSql for Phase {
    fn to_sql(&self, slot: Assign) -> rusqlite::Result<()> {
        slot.assign_int(*self as i64)
    }
}

impl FromSql for Phase {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let number = value.as_i64()?;
        [Phase::Learning, Phase::Review, Phase::Relearning]
            .into_iter()
            .find(|phase| *phase as i64 == number)
            .ok_or(FromSqlError::OutOfRange(number))
    }
}

fn time(row: &rusqlite::Row, column: usize) -> rusqlite::Result<DateTime<Utc>> {
    let millis = row.get(column)?;
    DateTime::from_timestamp_millis(millis).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            column,
            Type::Integer,
            format!("{millis} is not a time").into(),
        )
    })
}
