use std::fs;

use translat_ed::words::{self, Gender, Word};

const HEADER: &str = "id,word,article,plural,english,example_de,example_en,rank\n";
const NO_FIXES: &str = "id,word,article\n";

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
fn a_dash_is_not_a_plural() {
    let words = read(
        "x-a,Blorst,das,—,fog,,,1\nx-b,Drumpel,der,-,lump,,,2\n",
        NO_FIXES,
    );

    assert_eq!(words[0].plural, None);
    assert_eq!(words[1].plural, None);
}

#[test]
fn fixes_replace_the_article_of_the_matching_word_only() {
    let words = read(
        "x-a,Blorst,das,,fog,,,1\nx-b,Drumpel,das,,lump,,,2\nx-c,Zwirbe,das,,swirl,,,3\n",
        "id,word,article\nx-a,Blorst,die\nx-c,Andere,der\n",
    );

    let genders: Vec<_> = words.iter().map(|word| word.gender).collect();
    assert_eq!(
        genders,
        [Some(Gender::Die), Some(Gender::Das), Some(Gender::Das)]
    );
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

    let fixes = include_str!("../data/gender-fixes.csv");
    for line in fixes.lines().skip(1) {
        let [id, german, article] = line.split(',').collect::<Vec<_>>()[..] else {
            panic!("bad fix: {line}");
        };
        assert_eq!(word(id).german, german);
        assert_eq!(word(id).gender.unwrap().article(), article, "{german}");
    }
}
