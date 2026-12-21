//! Compiles the Swift bridge in `swift/` into a static library, for the Apple frameworks Rust
//! can't call directly.
use std::{env, fs, path::PathBuf, process::Command};

// Translation's types need macOS 15. Newer calls check the version at run time.
const SWIFT_TARGET: &str = "arm64-apple-macos15.0";

fn main() {
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let mut sources: Vec<PathBuf> = fs::read_dir("swift")
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "swift"))
        .collect();
    sources.sort();
    println!("cargo:rerun-if-changed=swift");

    let status = Command::new("xcrun")
        .args([
            "swiftc",
            "-emit-library",
            "-static",
            "-parse-as-library",
            "-O",
        ])
        .args(["-module-name", "Bridge", "-target", SWIFT_TARGET])
        .arg("-o")
        .arg(out.join("libbridge.a"))
        .args(&sources)
        .status()
        .expect("xcrun swiftc runs");
    assert!(status.success(), "the Swift bridge didn't compile");

    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=bridge");
    println!(
        "cargo:rustc-link-search=native={}/usr/lib/swift",
        sdk_path()
    );
    // The Swift runtime ships with macOS, in the system's shared cache.
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    for framework in [
        "Carbon",
        "CoreGraphics",
        "Foundation",
        "NaturalLanguage",
        "Translation",
        "Vision",
    ] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
}

fn sdk_path() -> String {
    let output = Command::new("xcrun")
        .args(["--sdk", "macosx", "--show-sdk-path"])
        .output()
        .expect("xcrun finds the macOS SDK");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}
