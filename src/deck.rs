//! Decides which flashcard comes next, and remembers progress.
mod memory;
mod store;

use std::{collections::HashMap, path::Path};

use anyhow::{Context, Result, bail};
use chrono::{DateTime, TimeDelta, Utc};

use crate::words::Word;
use memory::Memory;
use store::{Review, Store};

/// New words wait while this many cards are shaky.
pub const SHAKY_LIMIT: usize = 10;

/// A word's English to German card unlocks when its German to English card is passed this long
/// after its previous review.
pub const UNLOCK_GAP: TimeDelta = TimeDelta::days(7);

/// The numbers are saved to disk, so never change them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grade {
    Again = 1,
    Hard = 2,
    Good = 3,
    Easy = 4,
}

/// Which way a card asks. The numbers are saved to disk, so never change them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    GermanToEnglish = 1,
    EnglishToGerman = 2,
}

impl Direction {
    pub const ALL: [Direction; 2] = [Direction::GermanToEnglish, Direction::EnglishToGerman];
}

#[derive(Clone, Debug)]
pub struct Flashcard {
    pub word: Word,
    pub direction: Direction,
    /// Other German words with the same English, with their articles, so the learner knows
    /// which one is wanted.
    pub same_english: Vec<String>,
}

/// The words being learned, with their progress.
pub struct Deck {
    words: Vec<Word>,
    clock: Box<dyn Fn() -> DateTime<Utc>>,
    store: Store,
    /// May hold words that are no longer in the list.
    progress: HashMap<String, Progress>,
    last_graded: Option<(String, Direction)>,
}

/// Progress on a word. A direction has no card until it's first graded.
#[derive(Clone, Debug, Default)]
struct Progress {
    german_to_english: Option<Card>,
    english_to_german: Option<Card>,
    /// The English to German card may be shown.
    unlocked: bool,
    retired: bool,
}

/// Progress on one direction of a word.
#[derive(Clone, Debug)]
struct Card {
    memory: Memory,
    /// No Good or Easy since it was new or last graded Again.
    shaky: bool,
}

/// A card that could be shown now.
#[derive(Clone, Copy)]
struct Candidate<'a> {
    word: &'a Word,
    direction: Direction,
    /// `None` for a new card.
    card: Option<&'a Card>,
}

impl Progress {
    fn card(&mut self, direction: Direction) -> &mut Option<Card> {
        match direction {
            Direction::GermanToEnglish => &mut self.german_to_english,
            Direction::EnglishToGerman => &mut self.english_to_german,
        }
    }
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
            progress: store.progress().context(unreadable)?,
            last_graded: store.last_graded().context(unreadable)?,
            store,
        })
    }

    /// The card to show now, or `None` once every word is retired.
    ///
    /// The answer can change as time passes, so keep the card until it's graded or retired.
    pub fn next_card(&self) -> Option<Flashcard> {
        let candidates = self.candidates();
        let last = self.last_graded.as_ref();
        // One direction gives away the other, so move to another word if there is one.
        let next = self
            .pick(&candidates, |next| {
                last.is_none_or(|(id, _)| *id != next.word.id)
            })
            .or_else(|| {
                self.pick(&candidates, |next| {
                    last.is_none_or(|(_, direction)| *direction != next.direction)
                })
            })
            .or(candidates.first().copied())?;
        Some(Flashcard {
            word: next.word.clone(),
            direction: next.direction,
            same_english: self.same_english(next.word),
        })
    }

    /// Every card of the words still being learned, in list order.
    fn candidates(&self) -> Vec<Candidate<'_>> {
        let mut candidates = Vec::with_capacity(self.words.len() * 2);
        for word in &self.words {
            let progress = self.progress.get(&word.id);
            if progress.is_some_and(|progress| progress.retired) {
                continue;
            }
            candidates.push(Candidate {
                word,
                direction: Direction::GermanToEnglish,
                card: progress.and_then(|progress| progress.german_to_english.as_ref()),
            });
            if let Some(progress) = progress.filter(|progress| progress.unlocked) {
                candidates.push(Candidate {
                    word,
                    direction: Direction::EnglishToGerman,
                    card: progress.english_to_german.as_ref(),
                });
            }
        }
        candidates
    }

    /// Ties go to the first card in the list.
    fn pick<'a>(
        &self,
        candidates: &[Candidate<'a>],
        allowed: impl Fn(&Candidate) -> bool,
    ) -> Option<Candidate<'a>> {
        let now = (self.clock)();
        let shaky_count = candidates
            .iter()
            .filter(|candidate| candidate.card.is_some_and(|card| card.shaky))
            .count();
        let mut new_word = None;
        let mut new_unlocked = None;
        let mut seen = Vec::new();
        for candidate in candidates.iter().filter(|candidate| allowed(candidate)) {
            match (candidate.card, candidate.direction) {
                (Some(card), _) => seen.push((*candidate, card)),
                (None, Direction::GermanToEnglish) => new_word = new_word.or(Some(*candidate)),
                (None, Direction::EnglishToGerman) => {
                    new_unlocked = new_unlocked.or(Some(*candidate));
                }
            }
        }
        let seen_longest_ago = |shaky_only: bool| {
            seen.iter()
                .filter(|(_, card)| card.shaky || !shaky_only)
                .min_by_key(|(_, card)| card.memory.last_review)
                .map(|(candidate, _)| *candidate)
        };

        seen.iter()
            .filter(|(_, card)| card.memory.due <= now)
            .min_by_key(|(_, card)| (!card.memory.in_short_step(), card.memory.due))
            .map(|(candidate, _)| *candidate)
            .or_else(|| {
                if shaky_count < SHAKY_LIMIT {
                    new_unlocked.or(new_word)
                } else {
                    seen_longest_ago(true)
                }
            })
            .or_else(|| seen_longest_ago(false))
    }

    /// Retired words count too: the learner knows them, so could well answer with one.
    fn same_english(&self, answer: &Word) -> Vec<String> {
        let english = |word: &Word| word.english.as_deref().map(|e| e.trim().to_lowercase());
        let wanted = english(answer);
        let mut others = Vec::new();
        for word in &self.words {
            let name = word.with_article();
            if english(word) == wanted && name != answer.with_article() && !others.contains(&name) {
                others.push(name);
            }
        }
        others
    }

    /// Reschedules the card and logs the review. If saving fails, nothing changes.
    pub fn grade(&mut self, word_id: &str, direction: Direction, grade: Grade) -> Result<()> {
        self.check_in_list(word_id)?;
        let mut progress = self.progress.get(word_id).cloned().unwrap_or_default();
        if progress.retired {
            bail!("The word {word_id} is retired");
        }
        if direction == Direction::EnglishToGerman && !progress.unlocked {
            bail!("The word {word_id} is not unlocked from English to German");
        }
        let now = (self.clock)();
        let before = progress.card(direction).take();
        let card = Card {
            memory: Memory::after(before.as_ref().map(|card| &card.memory), grade, now),
            shaky: match grade {
                Grade::Again => true,
                Grade::Hard => before.as_ref().is_none_or(|card| card.shaky),
                Grade::Good | Grade::Easy => false,
            },
        };
        let unlocks = direction == Direction::GermanToEnglish
            && grade != Grade::Again
            && !progress.unlocked
            && before
                .as_ref()
                .is_some_and(|before| now - before.memory.last_review >= UNLOCK_GAP);
        progress.unlocked |= unlocks;
        self.store.save_grade(&Review {
            word_id,
            direction,
            grade,
            now,
            before: before.as_ref(),
            after: &card,
            unlocks,
        })?;
        *progress.card(direction) = Some(card);
        self.progress.insert(word_id.into(), progress);
        self.last_graded = Some((word_id.into(), direction));
        Ok(())
    }

    /// "I already know this": never shows the word again, in either direction.
    pub fn retire(&mut self, word_id: &str) -> Result<()> {
        self.check_in_list(word_id)?;
        self.store.save_retired(word_id, (self.clock)())?;
        self.progress.entry(word_id.into()).or_default().retired = true;
        Ok(())
    }

    fn check_in_list(&self, word_id: &str) -> Result<()> {
        if !self.words.iter().any(|word| word.id == word_id) {
            bail!("The word {word_id} is not in the list");
        }
        Ok(())
    }
}
