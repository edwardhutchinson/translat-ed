//! How well a word is remembered. The only code that uses the FSRS crate.
use chrono::{DateTime, TimeDelta, Utc};
use rs_fsrs::{FSRS, Parameters, Rating, State};

use super::Grade;

/// Many Again grades would otherwise shrink stability to zero, and the next sums give NaN.
const MIN_STABILITY: f64 = 0.001;

#[derive(Clone, Debug)]
pub struct Memory {
    pub due: DateTime<Utc>,
    pub last_review: DateTime<Utc>,
    /// Days until the chance of recall falls to 90%.
    pub stability: f64,
    pub difficulty: f64,
    pub reps: i32,
    pub lapses: i32,
    pub phase: Phase,
}

/// The numbers are saved to disk, so never change them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Learning = 1,
    Review = 2,
    Relearning = 3,
}

impl Memory {
    /// The memory after a grade. `before` is `None` for a new word.
    pub fn after(before: Option<&Memory>, grade: Grade, now: DateTime<Utc>) -> Self {
        // A clock that went backwards gives FSRS a negative gap, and NaN results.
        let now = before.map_or(now, |memory| now.max(memory.last_review));
        let card = before.map_or_else(Default::default, |memory| rs_fsrs::Card {
            due: memory.due,
            last_review: memory.last_review,
            stability: memory.stability,
            difficulty: memory.difficulty,
            reps: memory.reps,
            lapses: memory.lapses,
            state: match memory.phase {
                Phase::Learning => State::Learning,
                Phase::Review => State::Review,
                Phase::Relearning => State::Relearning,
            },
            // FSRS works these out again from `last_review`.
            elapsed_days: 0,
            scheduled_days: 0,
        });
        let rating = match grade {
            Grade::Again => Rating::Again,
            Grade::Hard => Rating::Hard,
            Grade::Good => Rating::Good,
            Grade::Easy => Rating::Easy,
        };
        let card = FSRS::new(Parameters::default())
            .next(card, now, rating)
            .card;
        Self {
            due: card.due,
            last_review: card.last_review,
            stability: card.stability.max(MIN_STABILITY),
            difficulty: card.difficulty,
            reps: card.reps,
            lapses: card.lapses,
            phase: match card.state {
                State::New | State::Learning => Phase::Learning,
                State::Review => Phase::Review,
                State::Relearning => Phase::Relearning,
            },
        }
    }

    /// From the last review to the due date it set.
    pub fn review_gap(&self) -> TimeDelta {
        self.due - self.last_review
    }

    /// Whether the card is due again within minutes, not days.
    pub fn in_short_step(&self) -> bool {
        matches!(self.phase, Phase::Learning | Phase::Relearning)
    }
}
