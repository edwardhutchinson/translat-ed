//! Decides which flashcard comes next, and remembers progress.
mod memory;
mod store;

use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

use anyhow::{Context, Result, bail};
use chrono::{DateTime, Utc};

use crate::words::Word;
use memory::Memory;
use store::Store;

/// New words wait while this many cards are shaky.
pub const SHAKY_LIMIT: usize = 10;

/// The numbers are saved to disk, so never change them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grade {
    Again = 1,
    Hard = 2,
    Good = 3,
    Easy = 4,
}

/// The words being learned, with their progress.
pub struct Deck {
    words: Vec<Word>,
    clock: Box<dyn Fn() -> DateTime<Utc>>,
    store: Store,
    /// May hold words that are no longer in the list.
    cards: HashMap<String, Card>,
    retired: HashSet<String>,
    last_graded: Option<String>,
}

/// Progress on a word that has been graded.
#[derive(Clone, Debug)]
struct Card {
    memory: Memory,
    /// No Good or Easy since it was new or last graded Again.
    shaky: bool,
}

impl Deck {
    /// Opens the progress saved in the data folder. `words` must be in rank order.
    pub fn open(
        data_dir: &Path,
        mut words: Vec<Word>,
        clock: impl Fn() -> DateTime<Utc> + 'static,
    ) -> Result<Self> {
        words.retain(|word| word.english.is_some());
        let store = Store::open(&data_dir.join("progress.db"))?;
        let unreadable = "Can't read your progress";
        Ok(Self {
            words,
            clock: Box::new(clock),
            cards: store.cards().context(unreadable)?,
            retired: store.retired().context(unreadable)?,
            last_graded: store.last_graded().context(unreadable)?,
            store,
        })
    }

    /// The card to show now, or `None` once every word is retired.
    ///
    /// The answer can change as time passes, so keep the card until it's graded or retired.
    pub fn next_card(&self) -> Option<&Word> {
        let now = (self.clock)();
        let active = || {
            self.words
                .iter()
                .filter(|word| !self.retired.contains(&word.id))
        };
        let shaky_count = active()
            .filter(|word| self.cards.get(&word.id).is_some_and(|card| card.shaky))
            .count();
        let others = active().filter(|word| Some(&word.id) != self.last_graded.as_ref());
        self.pick(others, shaky_count, now)
            .or_else(|| active().next())
    }

    /// Ties go to the first word in the list.
    fn pick<'a>(
        &self,
        words: impl Iterator<Item = &'a Word>,
        shaky_count: usize,
        now: DateTime<Utc>,
    ) -> Option<&'a Word> {
        let mut new = None;
        let mut seen = Vec::new();
        for word in words {
            match self.cards.get(&word.id) {
                Some(card) => seen.push((word, card)),
                None => new = new.or(Some(word)),
            }
        }
        let seen_longest_ago = |shaky_only: bool| {
            seen.iter()
                .filter(|(_, card)| card.shaky || !shaky_only)
                .min_by_key(|(_, card)| card.memory.last_review)
                .map(|(word, _)| *word)
        };

        seen.iter()
            .filter(|(_, card)| card.memory.due <= now)
            .min_by_key(|(_, card)| (!card.memory.in_short_step(), card.memory.due))
            .map(|(word, _)| *word)
            .or_else(|| {
                if shaky_count < SHAKY_LIMIT {
                    new
                } else {
                    seen_longest_ago(true)
                }
            })
            .or_else(|| seen_longest_ago(false))
    }

    /// Reschedules the word and logs the review. If saving fails, nothing changes.
    pub fn grade(&mut self, word_id: &str, grade: Grade) -> Result<()> {
        self.check_in_list(word_id)?;
        if self.retired.contains(word_id) {
            bail!("The word {word_id} is retired");
        }
        let now = (self.clock)();
        let before = self.cards.get(word_id);
        let card = Card {
            memory: Memory::after(before.map(|card| &card.memory), grade, now),
            shaky: match grade {
                Grade::Again => true,
                Grade::Hard => before.is_none_or(|card| card.shaky),
                Grade::Good | Grade::Easy => false,
            },
        };
        self.store.save_grade(word_id, grade, now, before, &card)?;
        self.cards.insert(word_id.into(), card);
        self.last_graded = Some(word_id.into());
        Ok(())
    }

    /// "I already know this": never shows the word again.
    pub fn retire(&mut self, word_id: &str) -> Result<()> {
        self.check_in_list(word_id)?;
        self.store.save_retired(word_id, (self.clock)())?;
        self.retired.insert(word_id.into());
        Ok(())
    }

    fn check_in_list(&self, word_id: &str) -> Result<()> {
        if !self.words.iter().any(|word| word.id == word_id) {
            bail!("The word {word_id} is not in the list");
        }
        Ok(())
    }
}
