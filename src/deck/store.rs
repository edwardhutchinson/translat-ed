//! Progress saved in SQLite. Times are Unix milliseconds.
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

use anyhow::{Context, Result, bail};
use chrono::{DateTime, Utc};
use rusqlite::{
    Connection, OptionalExtension, ToSql, params,
    types::{Assign, FromSql, FromSqlError, FromSqlResult, Type, ValueRef},
};

use super::{
    Card, Grade,
    memory::{Memory, Phase},
};

const SCHEMA_VERSION: i64 = 1;

/// The `_before` columns are empty for a new word's first review.
const SCHEMA: &str = "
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

pub struct Store(Connection);

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        Self::connect(path).with_context(|| format!("Can't open progress at {}", path.display()))
    }

    fn connect(path: &Path) -> Result<Self> {
        let mut connection = Connection::open(path)?;
        let transaction = connection.transaction()?;
        match transaction.pragma_query_value(None, "user_version", |row| row.get(0))? {
            0 => {
                transaction.execute_batch(SCHEMA)?;
                transaction.pragma_update(None, "user_version", SCHEMA_VERSION)?;
            }
            SCHEMA_VERSION => {}
            version => bail!("It has version {version}, but this app needs {SCHEMA_VERSION}"),
        }
        transaction.commit()?;
        Ok(Self(connection))
    }

    pub fn cards(&self) -> Result<HashMap<String, Card>> {
        let mut query = self.0.prepare(
            "SELECT word_id, due, last_review, stability, difficulty, reps, lapses, phase, shaky
             FROM cards",
        )?;
        let cards = query.query_map([], |row| {
            let card = Card {
                memory: Memory {
                    due: time(row, 1)?,
                    last_review: time(row, 2)?,
                    stability: row.get(3)?,
                    difficulty: row.get(4)?,
                    reps: row.get(5)?,
                    lapses: row.get(6)?,
                    phase: row.get(7)?,
                },
                shaky: row.get(8)?,
            };
            Ok((row.get(0)?, card))
        })?;
        Ok(cards.collect::<Result<_, _>>()?)
    }

    pub fn retired(&self) -> Result<HashSet<String>> {
        let mut query = self.0.prepare("SELECT word_id FROM retired")?;
        let ids = query.query_map([], |row| row.get(0))?;
        Ok(ids.collect::<Result<_, _>>()?)
    }

    pub fn last_graded(&self) -> Result<Option<String>> {
        Ok(self
            .0
            .query_row(
                "SELECT word_id FROM reviews ORDER BY id DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Saves the card and the review together, or neither.
    pub fn save_grade(
        &mut self,
        word_id: &str,
        grade: Grade,
        now: DateTime<Utc>,
        before: Option<&Card>,
        after: &Card,
    ) -> Result<()> {
        let transaction = self.0.transaction()?;
        let memory = before.map(|card| &card.memory);
        transaction.execute(
            "INSERT INTO reviews (
                word_id, reviewed_at, grade, due_before, last_review_before, stability_before,
                difficulty_before, reps_before, lapses_before, phase_before, shaky_before
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                word_id,
                now.timestamp_millis(),
                grade,
                memory.map(|memory| memory.due.timestamp_millis()),
                memory.map(|memory| memory.last_review.timestamp_millis()),
                memory.map(|memory| memory.stability),
                memory.map(|memory| memory.difficulty),
                memory.map(|memory| memory.reps),
                memory.map(|memory| memory.lapses),
                memory.map(|memory| memory.phase),
                before.map(|card| card.shaky),
            ],
        )?;
        transaction.execute(
            "INSERT OR REPLACE INTO cards (
                word_id, due, last_review, stability, difficulty, reps, lapses, phase, shaky
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                word_id,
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
