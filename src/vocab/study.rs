//! What the learner is doing with the current card.
use anyhow::{Error, Result};

use crate::deck::{Deck, Flashcard, Grade};

pub struct Study {
    deck: Deck,
    card: Option<Flashcard>,
    flipped: bool,
    confirming: bool,
    save_error: Option<Error>,
}

impl Study {
    pub fn new(deck: Deck) -> Self {
        Self {
            card: deck.next_card(),
            deck,
            flipped: false,
            confirming: false,
            save_error: None,
        }
    }

    /// Kept until it's graded or retired. `None` once every word is retired.
    pub fn card(&self) -> Option<&Flashcard> {
        self.card.as_ref()
    }

    pub fn flipped(&self) -> bool {
        self.flipped
    }

    /// Waiting for a yes or no to removing the word for good.
    pub fn confirming(&self) -> bool {
        self.confirming
    }

    pub fn save_error(&self) -> Option<&Error> {
        self.save_error.as_ref()
    }

    pub fn flip(&mut self) {
        self.flipped = true;
    }

    /// Does nothing before the flip.
    pub fn grade(&mut self, grade: Grade) {
        if self.flipped {
            self.finish_card(|deck, card| deck.grade(&card.word.id, card.direction, grade));
        }
    }

    pub fn ask_to_retire(&mut self) {
        self.confirming = true;
        self.save_error = None;
    }

    pub fn cancel_retire(&mut self) {
        self.confirming = false;
        self.save_error = None;
    }

    pub fn retire(&mut self) {
        self.finish_card(|deck, card| deck.retire(&card.word.id));
    }

    /// Moves to the next card, or stays on this one if saving fails.
    fn finish_card(&mut self, save: impl FnOnce(&mut Deck, &Flashcard) -> Result<()>) {
        let Some(card) = &self.card else {
            return;
        };
        match save(&mut self.deck, card) {
            Ok(()) => {
                self.card = self.deck.next_card();
                self.flipped = false;
                self.confirming = false;
                self.save_error = None;
            }
            Err(error) => self.save_error = Some(error),
        }
    }
}
