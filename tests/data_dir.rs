use std::{env, path::Path};

// The only test in this file, because it changes the process environment.
#[test]
fn can_be_changed_with_an_environment_variable() {
    unsafe {
        env::set_var("HOME", "/Users/someone");
        env::remove_var("TRANSLAT_ED_DATA_DIR");
    }
    assert_eq!(
        translat_ed::data_dir(),
        Path::new("/Users/someone/Library/Application Support/translat-ed")
    );

    unsafe { env::set_var("TRANSLAT_ED_DATA_DIR", "/tmp/elsewhere") };
    assert_eq!(translat_ed::data_dir(), Path::new("/tmp/elsewhere"));
}
