//! Safe wrappers for the Swift bridge in `swift/`, which reaches Apple's Swift-only frameworks.
use std::ffi::{CStr, CString, c_char};

use anyhow::{Context, Result};

unsafe extern "C" {
    fn bridge_free(pointer: *mut c_char);
    fn bridge_detect_language(text: *const c_char) -> *mut c_char;
    fn bridge_translate(
        text: *const c_char,
        from: *const c_char,
        to: *const c_char,
        output: *mut *mut c_char,
    ) -> i32;
}

/// How `translate` went. Matches the codes in `swift/Translate.swift`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranslateStatus {
    Ok,
    NotInstalled,
    Unsupported,
    Failed,
}

/// The main language of the text as a BCP 47 code like "de", if Apple can tell.
pub fn detect_language(text: &str) -> Result<Option<String>> {
    let text = c_string(text)?;
    Ok(unsafe { take(bridge_detect_language(text.as_ptr())) })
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
