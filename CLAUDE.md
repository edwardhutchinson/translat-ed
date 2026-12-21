# translat-ed

## Writing style

- Keep all docs and notes very succinct, in simple language.
- Use code comments sparingly, only when needed. Explain why, not what the code does.

## Build and test

Rust app for macOS, built with GPUI through `gpui-kit`. Verify every change yourself, end to end, before calling it done. Show the user PNGs when a screen's look changes: they review looks, you own function.

- **Checks**: `cargo fmt`, `cargo clippy --all-targets --all-features`, `cargo test`.
- **UI tests** (`tests/shell.rs`, `tests/vocab.rs`, `tests/translate.rs`, shared helpers in `tests/support/`): press keys and click in a headless window, then assert on state.
- **Apple bridge** (`swift/`, built by `build.rs`): Swift code for Apple's Swift-only frameworks, called through `src/bridge.rs`. Apple's translator waits on the main thread, so `tests/apple.rs` runs there.
- **Screenshots** (`tests/screenshots.rs`): `cargo test --test screenshots` writes PNGs to `target/screenshots/`. Open and look at them. Add each new screen here. Call `render_frame` before capturing, or you get the previous frame.
- **Real app**: send one command per line, get one JSON reply each. Use absolute paths.

  ```sh
  printf 'find id:vocab\nclick role:treeitem label:Vocab\nkey space\nscreenshot /abs/path.png\nquit\n' \
    | GPUI_KIT_DRIVER=stdin cargo run --features driver
  ```

Keep the app testable:

- Open windows with `gpui_kit::open_window`. The driver can't see others.
- Give anything a test needs an `.id()`, `.role()`, `.aria_label()` and `.test_support()`. Tests can't read drawn text, only labels.
- Keep logic out of views, so it can be tested without a window.
- Pass in the clock, data folder and word list. Tests use made-up words and a temp folder, so the user's real progress stays untouched.

## Agent skills

### Issue tracker

Issues and specs live in GitHub Issues for `edwardhutchinson/translat-ed`, via the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

The five canonical triage roles, each using its default label name. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: `CONTEXT.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.
