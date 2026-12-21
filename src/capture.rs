//! Capture part of the screen from any app with a system-wide hotkey, and translate it.
use std::{fs, io::ErrorKind, path::PathBuf, process::Command, sync::OnceLock};

use anyhow::{Context as _, Result};
use futures::{
    StreamExt,
    channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded},
};
use gpui_kit::{AnyWindowHandle, AppContext, AsyncApp, Context, Keystroke, WeakEntity, Window};

use crate::{bridge, shell::Shell, translate::Translate};

/// Works in every app, like ⌘⇧4.
pub const HOTKEY: &str = "ctrl-alt-cmd-t";

pub const NO_PERMISSION: &str = "translat-ed needs Screen Recording permission to capture \
    the screen. Open System Settings, go to Privacy & Security, then Screen & System Audio \
    Recording, and turn on translat-ed (or the terminal you run it from). Then quit and reopen \
    translat-ed.";

/// How a capture went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Capture {
    /// The picked region, as a PNG.
    Image(Vec<u8>),
    /// Esc in the region picker.
    Cancelled,
    NoPermission,
    Failed(String),
}

/// Shows a capture in Translate and brings the app forward. A cancelled capture changes nothing.
pub fn show(capture: Capture, shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    let image = match capture {
        Capture::Cancelled => return,
        Capture::Image(image) => Ok(image),
        Capture::NoPermission => Err(NO_PERMISSION.to_owned()),
        Capture::Failed(error) => Err(format!("Couldn't capture the screen: {error}")),
    };
    let Some(translate) = shell.show_tool::<Translate>(window, cx) else {
        return;
    };
    cx.activate(true);
    window.activate_window();
    translate.update(cx, |translate, cx| match image {
        Ok(image) => translate.translate_image(image, window, cx),
        Err(message) => translate.show_error(&message, cx),
    });
}

/// Registers [`HOTKEY`], then captures and shows a region each time it's pressed.
pub async fn listen(
    window: AnyWindowHandle,
    shell: WeakEntity<Shell>,
    cx: &mut AsyncApp,
) -> Result<()> {
    let mut presses = register()?;
    // The test driver can't press keys in other apps, so it presses the hotkey in ours.
    #[cfg(feature = "driver")]
    cx.update(|cx| {
        cx.on_action(|_: &PressHotkey, _| pressed());
        cx.bind_keys([gpui_kit::KeyBinding::new(HOTKEY, PressHotkey, None)]);
    });
    while presses.next().await.is_some() {
        let capture = if bridge::can_record_screen() {
            cx.background_spawn(async { pick_region() }).await
        } else {
            bridge::ask_to_record_screen();
            Capture::NoPermission
        };
        // Presses while the picker was open would open it again.
        while let Ok(()) = presses.try_recv() {}
        cx.update_window(window, |_, window, cx| {
            shell.update(cx, |shell, cx| show(capture, shell, window, cx))
        })??;
    }
    Ok(())
}

#[cfg(feature = "driver")]
gpui_kit::actions!(translat_ed, [PressHotkey]);

static PRESSES: OnceLock<UnboundedSender<()>> = OnceLock::new();

extern "C" fn pressed() {
    if let Some(presses) = PRESSES.get() {
        presses.unbounded_send(()).ok();
    }
}

fn register() -> Result<UnboundedReceiver<()>> {
    let (sender, receiver) = unbounded();
    PRESSES
        .set(sender)
        .map_err(|_| anyhow::anyhow!("The hotkey is already registered"))?;
    let (key_code, modifiers) =
        carbon_hotkey(HOTKEY).context("The hotkey has a key Carbon can't register")?;
    bridge::register_hotkey(key_code, modifiers, pressed)?;
    Ok(receiver)
}

/// Opens the system's region picker and waits for a region or Esc.
fn pick_region() -> Capture {
    let file = capture_file();
    let picked = Command::new("/usr/sbin/screencapture")
        .args(["-i", "-t", "png"])
        .arg(&file)
        .output();
    let picked = match picked {
        Ok(picked) => picked,
        Err(error) => return Capture::Failed(error.to_string()),
    };
    let image = match fs::read(&file) {
        Ok(image) => {
            fs::remove_file(&file).ok();
            Some(image)
        }
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => return Capture::Failed(error.to_string()),
    };
    capture_outcome(
        picked.status.code(),
        &String::from_utf8_lossy(&picked.stderr),
        image,
    )
}

/// What a run of `screencapture -i` gave: its exit code (none if a signal stopped it), what it
/// printed to stderr, and the image it wrote, if any.
pub fn capture_outcome(exit_code: Option<i32>, stderr: &str, image: Option<Vec<u8>>) -> Capture {
    if let Some(image) = image.filter(|image| !image.is_empty()) {
        return Capture::Image(image);
    }
    // Esc and real failures can both exit with 1. Only failures say why.
    let stderr = stderr.trim();
    if !stderr.is_empty() {
        return Capture::Failed(stderr.to_owned());
    }
    match exit_code {
        Some(_) => Capture::Cancelled,
        None => Capture::Failed("screencapture was stopped".into()),
    }
}

fn capture_file() -> PathBuf {
    std::env::temp_dir().join(format!("translat-ed-capture-{}.png", std::process::id()))
}

/// The Carbon virtual key code and modifier mask for a keystroke like "ctrl-alt-cmd-t", if its
/// key is a letter.
pub fn carbon_hotkey(keystroke: &'static str) -> Option<(u32, u32)> {
    // Carbon's key codes for A to Z on an ANSI keyboard.
    const LETTERS: [u32; 26] = [
        0, 11, 8, 2, 14, 3, 5, 4, 34, 38, 40, 37, 46, 45, 31, 35, 12, 15, 1, 17, 32, 9, 13, 7, 16,
        6,
    ];
    let keystroke = Keystroke::parse(keystroke).ok()?;
    let [letter @ b'a'..=b'z'] = keystroke.key.as_bytes() else {
        return None;
    };
    let modifiers = &keystroke.modifiers;
    let mask = [
        (modifiers.platform, 0x100),
        (modifiers.shift, 0x200),
        (modifiers.alt, 0x800),
        (modifiers.control, 0x1000),
    ]
    .into_iter()
    .filter(|(held, _)| *held)
    .map(|(_, bit)| bit)
    .sum();
    Some((LETTERS[(letter - b'a') as usize], mask))
}
