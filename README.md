# translat-ed

A Rust desktop app to help me with my German language learning.

## Run it

You need macOS, Rust, full Xcode and Apple's Metal Toolchain:

```sh
xcodebuild -downloadComponent MetalToolchain
python3 scripts/fetch_words.py
cargo run
```

Translate uses Apple's on-device translator, so it needs macOS 26 with German and English installed in System Settings → General → Language & Region → Translation Languages.

`fetch_words.py` downloads the word list and is safe to run again. The list has mixed licences, so keep it out of git.

Run the tests with `cargo test`. Screenshots go to `target/screenshots/`.
