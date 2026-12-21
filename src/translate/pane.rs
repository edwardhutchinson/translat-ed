//! What the output pane shows, and which request it waits for. No GPUI here.
use anyhow::Result;

use crate::{
    ocr::reflow,
    translator::{Direction, Language, Translation},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    Empty,
    /// Reading the text in an image.
    Reading,
    Translating,
    Done(Translation),
    Failed(String),
}

/// A translation to run off the main thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub id: u64,
    pub text: String,
    pub direction: Option<Direction>,
}

#[derive(Debug)]
pub struct Pane {
    output: Output,
    latest: u64,
    /// The text of the latest request, which the shown result comes from.
    text: String,
}

impl Default for Pane {
    fn default() -> Self {
        Self {
            output: Output::Empty,
            latest: 0,
            text: String::new(),
        }
    }
}

impl Pane {
    pub fn output(&self) -> &Output {
        &self.output
    }

    /// Starts translating, unless there's nothing to translate.
    pub fn start(&mut self, text: &str, direction: Option<Direction>) -> Option<Job> {
        if text.trim().is_empty() {
            return None;
        }
        self.latest += 1;
        self.output = Output::Translating;
        self.text = text.to_owned();
        Some(Job {
            id: self.latest,
            text: text.to_owned(),
            direction,
        })
    }

    /// Starts reading an image. Returns the request's id for [`Pane::finish_reading`].
    pub fn start_reading(&mut self) -> u64 {
        self.latest += 1;
        self.output = Output::Reading;
        self.latest
    }

    /// Takes the text read from an image, reflows it and starts translating it from German to English,
    /// unless a newer request has started since or no text was found.
    pub fn finish_reading(&mut self, id: u64, result: Result<String>) -> Option<Job> {
        if id != self.latest {
            return None;
        }
        let text = match result {
            Ok(text) if text.trim().is_empty() => {
                self.output = Output::Failed("No text found in the image.".into());
                return None;
            }
            Ok(text) => text,
            Err(error) => {
                self.output = Output::Failed(format!("{error:#}"));
                return None;
            }
        };
        let direction = Direction::new(Language::german(), Language::english());
        self.start(&reflow(&text), Some(direction))
    }

    /// Shows an error, and drops the result of any request still running.
    pub fn fail(&mut self, message: &str) {
        self.latest += 1;
        self.output = Output::Failed(message.to_owned());
    }

    /// Translates the shown result's text again, the other way. Later edits to the input
    /// aren't used, as the direction was worked out for this text.
    pub fn swap(&mut self) -> Option<Job> {
        let Output::Done(translation) = &self.output else {
            return None;
        };
        let direction = translation.direction().swapped();
        let text = self.text.clone();
        self.start(&text, Some(direction))
    }

    /// Shows the result, unless a newer request has started since.
    pub fn finish(&mut self, id: u64, result: Result<Translation>) {
        if id != self.latest {
            return;
        }
        self.output = match result {
            Ok(translation) => Output::Done(translation),
            Err(error) => Output::Failed(format!("{error:#}")),
        };
    }
}
