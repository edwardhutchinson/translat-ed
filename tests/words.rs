use std::{collections::HashSet, fs};

use translat_ed::words::{self, Gender, Word};

const HEADER: &str = "id,word,article,plural,english,example_de,example_en,rank\n";
const NO_FIXES: &str = "id,word,article,plural\n";

fn read(rows: &str, fixes: &str) -> Vec<Word> {
    words::read(format!("{HEADER}{rows}").as_bytes(), fixes.as_bytes()).unwrap()
}

#[test]
fn loads_every_field() {
    let words = read(
        "x-flimmel,Flimmel,der,Flimmeln,\"glimmer, spark\",\"Der Flimmel ist grün, oder?\",\"The glimmer is green, right?\",7\n",
        NO_FIXES,
    );

    assert_eq!(
        words,
        [Word {
            id: "x-flimmel".into(),
            german: "Flimmel".into(),
            gender: Some(Gender::Der),
            plural: Some("Flimmeln".into()),
            english: Some("glimmer, spark".into()),
            example: Some("Der Flimmel ist grün, oder?".into()),
            example_english: Some("The glimmer is green, right?".into()),
            rank: 7,
        }]
    );
}

#[test]
fn keeps_words_with_missing_fields() {
    let words = read("x-quarnland,Quarnland,,,,,,1\n", NO_FIXES);

    assert_eq!(words[0].german, "Quarnland");
    assert_eq!(words[0].gender, None);
    assert_eq!(words[0].plural, None);
    assert_eq!(words[0].english, None);
    assert_eq!(words[0].example, None);
    assert_eq!(words[0].example_english, None);
}

#[test]
fn reads_plural_markers() {
    let words = read(
        "x-a,Blorst,das,—,fog,,,1\nx-b,Drumpel,der,-,lump,,,2\n",
        NO_FIXES,
    );

    assert_eq!(words[0].plural, None);
    assert_eq!(words[1].plural.as_deref(), Some("Drumpel"));
}

#[test]
fn fixes_change_only_the_filled_in_fields() {
    let words = read(
        "x-a,Blorst,das,Blorste,fog,,,1\nx-b,Drumpel,,Drumpels,lump,,,2\nx-c,Zwirbe,die,-,swirl,,,3\n",
        "id,word,article,plural\nx-a,Blorst,,Blörste\nx-b,Drumpel,der,\nx-c,Zwirbe,das,—\n",
    );

    let fixed: Vec<_> = words
        .iter()
        .map(|word| (word.gender, word.plural.as_deref()))
        .collect();
    assert_eq!(
        fixed,
        [
            (Some(Gender::Das), Some("Blörste")),
            (Some(Gender::Der), Some("Drumpels")),
            (Some(Gender::Das), None),
        ]
    );
}

#[test]
fn fixes_need_both_the_id_and_the_word_to_match() {
    let words = read(
        "x-a,Blorst,das,,fog,,,1\n",
        "id,word,article,plural\nx-a,Andere,der,\nx-b,Blorst,die,\n",
    );

    assert_eq!(words[0].gender, Some(Gender::Das));
}

#[test]
fn sorts_by_rank_and_keeps_file_order_for_ties() {
    let words = read(
        "x-late,spät,,,late,,,10\nx-z,zuerst,,,first,,,2\nx-a,auch,,,also,,,2\n",
        NO_FIXES,
    );

    let ids: Vec<_> = words.iter().map(|word| word.id.as_str()).collect();
    assert_eq!(ids, ["x-z", "x-a", "x-late"]);
}

#[test]
fn rejects_repeated_ids() {
    let rows = format!("{HEADER}x-a,eins,,,one,,,1\nx-a,zwei,,,two,,,2\n");
    let error = words::read(rows.as_bytes(), NO_FIXES.as_bytes()).unwrap_err();

    assert!(error.to_string().contains("x-a"), "{error}");
}

#[test]
fn loads_from_the_data_folder() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("words.csv"),
        format!("{HEADER}x-a,Blorst,das,,fog,,,1\n"),
    )
    .unwrap();

    assert_eq!(words::load(dir.path()).unwrap()[0].id, "x-a");
}

#[test]
fn a_missing_list_names_the_command_to_run() {
    let dir = tempfile::tempdir().unwrap();
    let error = words::load(dir.path()).unwrap_err().to_string();

    assert!(error.contains("python3 scripts/fetch_words.py"), "{error}");
}

#[test]
fn a_list_with_nothing_to_learn_is_an_error() {
    for rows in ["", HEADER, &format!("{HEADER}x-a,Blorst,das,,,,,1\n")] {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("words.csv"), rows).unwrap();
        let error = words::load(dir.path()).unwrap_err().to_string();

        assert!(error.contains("is empty"), "{error}");
        assert!(error.contains("python3 scripts/fetch_words.py"), "{error}");
    }
}

/// Checks the downloaded list. Run with `cargo test --test words -- --ignored --nocapture`.
#[test]
#[ignore = "needs the downloaded word list"]
fn real_list() {
    let words = words::load(&translat_ed::data_dir()).unwrap();
    let word = |id: &str| words.iter().find(|word| word.id == id).unwrap();

    println!("{} words", words.len());
    for id in ["a1-der", "b1-steuer", "b2-diagramm", "a1-deutschland"] {
        println!("{:#?}", word(id));
    }
    assert_eq!(words.len(), 5009);
    assert_eq!(words[0].id, "a1-der");

    let mut fixed = HashSet::new();
    let mut fixes = csv::Reader::from_path("data/word-fixes.csv").unwrap();
    for fix in fixes.deserialize() {
        let (id, german, article, plural): (String, String, String, String) = fix.unwrap();
        let word = words
            .iter()
            .find(|word| word.id == id && word.german == german)
            .unwrap_or_else(|| panic!("the fix for {id} ({german}) matches no word"));
        if !article.is_empty() {
            assert_eq!(word.gender.unwrap().article(), article, "{german}");
        }
        if !plural.is_empty() {
            let expected = (plural != "—").then_some(plural);
            assert_eq!(word.plural, expected, "{german}");
        }
        assert!(fixed.insert(id), "{german} has two fixes");
    }
}
