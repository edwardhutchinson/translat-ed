//! Safe wrappers for the Swift bridge in `swift/`, which reaches Apple's Swift-only frameworks.
use std::ffi::{CStr, CString, c_char};

use anyhow::{Context, Result};

unsafe extern "C" {
    fn bridge_free(pointer: *mut c_char);
    fn bridge_language_guesses(text: *const c_char, german_or_english: bool) -> *mut c_char;
    fn bridge_translate(
        text: *const c_char,
        from: *const c_char,
        to: *const c_char,
        output: *mut *mut c_char,
    ) -> i32;
    fn bridge_read_text(bytes: *const u8, length: usize, output: *mut *mut c_char) -> i32;
}

/// How `translate` went. Matches the codes in `swift/Translate.swift`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranslateStatus {
    Ok,
    NotInstalled,
    Unsupported,
    Failed,
}

/// Likely languages of the text as BCP 47 codes like "de", with their probability, most likely
/// first. With `german_or_english`, Apple picks between only those two.
pub fn language_guesses(text: &str, german_or_english: bool) -> Result<Vec<(String, f64)>> {
    let text = c_string(text)?;
    let lines = unsafe { take(bridge_language_guesses(text.as_ptr(), german_or_english)) }
        .unwrap_or_default();
    Ok(lines
        .lines()
        .filter_map(|line| {
            let (code, probability) = line.split_once(' ')?;
            Some((code.to_owned(), probability.parse().ok()?))
        })
        .collect())
}

/// Translates on device. The text is the translation when `Ok`, and an error message otherwise.
pub fn translate(text: &str, from: &str, to: &str) -> Result<(TranslateStatus, String)> {
    let (text, from, to) = (c_string(text)?, c_string(from)?, c_string(to)?);
    let mut output = std::ptr::null_mut();
    let status =
        unsafe { bridge_translate(text.as_ptr(), from.as_ptr(), to.as_ptr(), &mut output) };
    let output = unsafe { take(output) }.unwrap_or_default();
    let status = match status {
        0 => TranslateStatus::Ok,
        1 => TranslateStatus::NotInstalled,
        2 => TranslateStatus::Unsupported,
        _ => TranslateStatus::Failed,
    };
    Ok((status, output))
}

/// German text in an image, one line per line found. Takes PNG, JPEG, TIFF and the like.
pub fn read_text(image: &[u8]) -> Result<String> {
    let mut output = std::ptr::null_mut();
    let status = unsafe { bridge_read_text(image.as_ptr(), image.len(), &mut output) };
    let output = unsafe { take(output) }.unwrap_or_default();
    match status {
        0 => Ok(output),
        _ => anyhow::bail!("Couldn't read the image: {output}"),
    }
}

fn c_string(text: &str) -> Result<CString> {
    CString::new(text).context("the text has a null character")
}

/// Copies a string the bridge made, then frees it.
unsafe fn take(pointer: *mut c_char) -> Option<String> {
    if pointer.is_null() {
        return None;
    }
    let text = unsafe { CStr::from_ptr(pointer) }
        .to_string_lossy()
        .into_owned();
    unsafe { bridge_free(pointer) };
    Some(text)
}
