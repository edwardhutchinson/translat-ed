//! Reads the text in an image, kept apart from translation so either provider can change alone.
use anyhow::Result;

use crate::bridge;

/// An image-to-text provider. Runs off the main thread, so it may block.
pub trait Ocr: Send + Sync {
    /// The text in the image, as PNG, JPEG, TIFF or similar bytes. Empty when there is none.
    fn read(&self, image: &[u8]) -> Result<String>;
}

/// Apple's Vision, on device, set for German.
pub struct AppleOcr;

impl Ocr for AppleOcr {
    fn read(&self, image: &[u8]) -> Result<String> {
        bridge::read_text(image)
    }
}

/// Turns the lines read from an image back into paragraphs. Lines within a paragraph join with
/// a space, and a word split by a line-end hyphen joins up again. Blank lines mark paragraphs.
pub fn reflow(text: &str) -> String {
    let mut paragraphs = Vec::new();
    for block in text.split("\n\n") {
        let mut paragraph = String::new();
        for line in block.lines().map(str::trim).filter(|line| !line.is_empty()) {
            if paragraph.is_empty() {
                paragraph.push_str(line);
            } else if split_word(&paragraph) {
                // A capital after the hyphen means a compound like Ost-West, so the hyphen stays.
                if line.starts_with(char::is_lowercase) {
                    paragraph.pop();
                }
                paragraph.push_str(line);
            } else {
                paragraph.push(' ');
                paragraph.push_str(line);
            }
        }
        if !paragraph.is_empty() {
            paragraphs.push(paragraph);
        }
    }
    paragraphs.join("\n\n")
}

/// Ends with a hyphen straight after a letter, as in "Maß-".
fn split_word(text: &str) -> bool {
    let mut chars = text.chars().rev();
    chars.next() == Some('-') && chars.next().is_some_and(char::is_alphabetic)
}
