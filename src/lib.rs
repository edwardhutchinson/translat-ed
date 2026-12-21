pub mod bridge;
pub mod capture;
pub mod deck;
pub mod ocr;
pub mod shell;
pub mod tool;
pub mod translate;
pub mod translator;
pub mod ui;
pub mod vocab;
pub mod words;

use std::{env, path::PathBuf};

use gpui_kit::{
    AnyWindowHandle, App, AppContext, Bounds, Entity, KeyBinding, Result, Task, TitlebarOptions,
    WindowBounds, WindowOptions, px, size,
};

use shell::Shell;
use tool::Tool;

gpui_kit::actions!(translat_ed, [Quit]);

pub fn init(cx: &mut App) {
    gpui_kit::init(cx);
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
}

/// Where the word list and progress live.
pub fn data_dir() -> PathBuf {
    match env::var_os("TRANSLAT_ED_DATA_DIR") {
        Some(dir) if !dir.is_empty() => dir.into(),
        _ => env::home_dir()
            .expect("macOS users have a home folder")
            .join("Library/Application Support/translat-ed"),
    }
}

pub fn open_window(
    tools: Vec<Tool>,
    cx: &mut App,
) -> Task<Result<(AnyWindowHandle, Entity<Shell>)>> {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(960.), px(640.)),
            cx,
        ))),
        window_min_size: Some(size(px(640.), px(480.))),
        titlebar: Some(TitlebarOptions {
            title: Some("translat-ed".into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    // The test driver only sees windows opened through `gpui_kit`.
    gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| Shell::new(tools, window, cx))
    })
}
