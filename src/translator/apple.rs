//! Apple's on-device translation: free, offline and with no key, but only for installed languages.
use std::fmt;

use anyhow::{Result, anyhow, bail};

use super::{Direction, Language, Translation, Translator};
use crate::bridge::{self, TranslateStatus};

pub const SETTINGS_PATH: &str =
    "System Settings → General → Language & Region → Translation Languages";

/// A language pack the translation needs isn't downloaded yet.
#[derive(Debug)]
pub struct NotInstalled(pub Direction);

impl fmt::Display for NotInstalled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Direction { from, to } = &self.0;
        let (from, to) = (from.name(), to.name());
        write!(
            f,
            "The {from} and {to} languages aren't installed. Download them in {SETTINGS_PATH}."
        )
    }
}

impl std::error::Error for NotInstalled {}

pub struct AppleTranslator;

impl Translator for AppleTranslator {
    fn translate(&self, text: &str, direction: Option<Direction>) -> Result<Translation> {
        let direction = match direction {
            Some(direction) => direction,
            None => {
                let language = bridge::detect_language(text)?
                    .ok_or_else(|| anyhow!("Can't tell which language this is."))?;
                Direction::for_text_in(Language::new(language))
            }
        };
        let (status, output) = bridge::translate(text, direction.from.code(), direction.to.code())?;
        match status {
            TranslateStatus::Ok => Ok(Translation {
                text: output,
                from: direction.from,
                to: direction.to,
            }),
            TranslateStatus::NotInstalled => Err(NotInstalled(direction).into()),
            TranslateStatus::Unsupported => {
                bail!("Apple can't translate {direction}.")
            }
            TranslateStatus::Failed => bail!("Translation failed: {output}"),
        }
    }
}
