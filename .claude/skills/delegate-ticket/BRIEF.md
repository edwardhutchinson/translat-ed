# Brief for ticket subagents

You own one ticket, from reading it to a tested commit. `CLAUDE.md` has the build, test and style rules, and they all apply.

## The project

A personal macOS app for learning German, written in Rust. The first tool is Vocab: endless flashcards with spaced repetition. The user grades themselves. More tools will come later.

- `src/lib.rs`: app setup and opening the window.
- `src/tool.rs`: the list of tools. A new tool is a module with a `ToolView`, plus one line here.
- `src/shell.rs`: the window, with the sidebar and the selected tool.
- `src/vocab.rs`: the Vocab tool. `vocab/study.rs` holds the card being studied, with flip, grade and remove, and no GPUI.
- `src/words.rs`: loads the word list in rank order (level first, then most common) and applies `data/word-fixes.csv`, our hand-made corrections.
- `src/deck.rs`: picks the next card in either direction, saves grades, unlocks and retired words. `deck/memory.rs` wraps FSRS, and `deck/store.rs` is the SQLite file `progress.db`.
- `scripts/fetch_words.py`: downloads the list to the data folder, `translat_ed::data_dir()`.
- `src/translate.rs`: the Translate tool. `translate/pane.rs` holds the output state, with no GPUI. `src/translator.rs` is the `Translator` trait, and `translator/apple.rs` the Apple provider.
- `src/bridge.rs` and `swift/`: the Swift bridge to Apple's frameworks. `build.rs` compiles every file in `swift/`. Add new frameworks to its link list.
- `src/ocr.rs`: the `Ocr` trait, Apple Vision, and `reflow` for wrapped lines. `Translate::translate_image` runs the screenshot flow from image bytes.
- `src/capture.rs` and `swift/ScreenCapture.swift`: the ⌃⌥⌘T Carbon hotkey and `screencapture -i`. `Shell::show_tool::<V>()` selects a tool by view type.
- `src/ui.rs`: view helpers both tools share.
- `tests/`: headless UI tests and screenshots.

The repo is public. Word list data has mixed licences, so it stays out of git, including in test fixtures. Make up sample words.

## How to work

1. Read the ticket, then the code it touches.
2. Work test first, one behaviour at a time: failing test, then the code that passes it. Test through public interfaces, with expected values worked out from the ticket.
3. Build only what the ticket asks for. Prefer small modules with simple interfaces.
4. Run all the checks in `CLAUDE.md`. For UI work, also look at your PNGs and drive the real app.
5. Go through every "Done when" box and confirm it with something you ran.
6. Make one commit on the current branch, with `Refs #N` in the message. The captain reviews, pushes and closes.

If the ticket is unclear, take the simplest reading and report it. Stop and report only if you're truly blocked.

## Gotchas

- In this shell `gh` can't find the repo. Pass `--repo edwardhutchinson/translat-ed`.
- Apple's async APIs wait on the main run loop. Tests that call them need `harness = false`, as in `tests/apple.rs`.
- Don't leave the user's clipboard changed after driving the real app.

- This terminal has no Screen Recording or Accessibility permission, so real screen capture and keys sent to other apps can't be checked here. Give Ed steps instead.

## GPUI tips

- Import everything from `gpui_kit`, which re-exports GPUI. Components are in `gpui_kit::component`.
- GPUI is newer than your training data. Read its source in `~/.cargo/registry/src/*/`: `gpui-0.3.0`, `gpui-component-1.0.0`, `gpui-kit-1.0.0`. `gpui-kit-1.0.0/TESTING.md` covers UI tests, and `src/driver/command.rs` lists the driver commands.
- GPUI has no logger here, so `detach_and_log_err` errors vanish. Print to stderr if you need them.
- The window's root view is `gpui_kit::component::Root`, not `Shell`.
- Some methods need a trait in scope. `detach_and_log_err` needs `gpui_kit::TaskExt`.
- The shell passes key presses to the open tool through `ToolView::on_key`, even while the sidebar has focus.
- Ignore held keys (`is_held`) and clicks after the first in a double-click, or one press can act on two cards.
- In headless tests, call `window.bounds_changed(cx)` after `window.resize`.
- Take colours from `cx.theme()` where possible, and check both light and dark.

## Report back

In under 200 words: the commit, each "Done when" box with its evidence, PNG paths, anything you assumed or left out, and anything that would have saved you time.
