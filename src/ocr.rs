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
