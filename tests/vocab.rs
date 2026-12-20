mod support;

use chrono::TimeDelta;
use gpui_kit::{
    AnyWindowHandle, App, AppContext, MouseButton, TestAppContext, Window, point, px,
    test::{ClickOptions, TestEventExt, TestQueryExt, TestWindowExt},
};
use rusqlite::Connection;
use support::{Clock, WORDS, clock, vocab, words};
use tempfile::TempDir;
use translat_ed::{tool::Tool, vocab as vocab_tool};

async fn open(cx: &mut TestAppContext, tool: Tool) -> AnyWindowHandle {
    cx.update(translat_ed::init);
    cx.update(|cx| translat_ed::open_window(vec![tool], cx))
        .await
        .unwrap()
        .0
}

struct Session {
    dir: TempDir,
    clock: Clock,
    window: AnyWindowHandle,
}

impl Session {
    async fn start(cx: &mut TestAppContext, csv: &str) -> Self {
        let (dir, clock) = (tempfile::tempdir().unwrap(), clock());
        let window = open(cx, vocab(dir.path(), words(csv), &clock)).await;
        Self { dir, clock, window }
    }

    fn run(&self, cx: &mut TestAppContext, test: impl FnOnce(&mut Window, &mut App)) {
        cx.update_window(self.window, |_, window, cx| {
            window.render_frame(cx);
            test(window, cx);
        })
        .unwrap();
    }

    fn database(&self) -> Connection {
        Connection::open(self.dir.path().join("progress.db")).unwrap()
    }

    fn retired(&self) -> i64 {
        self.database()
            .query_row("SELECT count(*) FROM retired", [], |row| row.get(0))
            .unwrap()
    }

    /// Every saved review as word and grade, oldest first.
    fn reviews(&self) -> Vec<(String, i64)> {
        self.database()
            .prepare("SELECT word_id, grade FROM reviews ORDER BY id")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }
}

fn text(window: &Window, id: &'static str) -> String {
    let field = window.find(id);
    assert!(field.visible(), "{id} is hidden");
    field.label().unwrap().to_owned()
}

fn remove(window: &mut Window, cx: &mut App) {
    window.press("k", cx);
    window.press("enter", cx);
}

fn absent(window: &Window, ids: &[&'static str]) {
    for id in ids {
        assert!(window.try_find(*id).is_none(), "{id} is on screen");
    }
}

const BACK_ONLY: [&str; 9] = [
    "article",
    "translation",
    "plural",
    "example",
    "example-english",
    "grade-again",
    "grade-hard",
    "grade-good",
    "grade-easy",
];

#[gpui_kit::test]
async fn space_flips_the_card_without_a_click_first(cx: &mut TestAppContext) {
    let session = Session::start(cx, WORDS).await;
    session.run(cx, |window, cx| {
        assert_eq!(text(window, "word"), "Hund");
        absent(window, &BACK_ONLY);
        for element in window.elements() {
            let label = element.label().unwrap_or_default().to_lowercase();
            assert!(
                !label.split_whitespace().any(|word| word == "der"),
                "the front gives away the article: {label}"
            );
        }
        let front = window.find("word").bounds();

        window.press("space", cx);
        assert_eq!(text(window, "article"), "der");
        assert_eq!(text(window, "word"), "Hund");
        assert_eq!(text(window, "translation"), "dog");
        assert_eq!(text(window, "plural"), "Plural: Hunde");
        assert_eq!(text(window, "example"), "Der Hund schläft unter dem Tisch.");
        assert_eq!(
            text(window, "example-english"),
            "The dog sleeps under the table."
        );
        assert_eq!(window.find("word").bounds(), front, "the word moved");

        window.press("space", cx);
        assert_eq!(text(window, "translation"), "dog");
    });
    assert_eq!(session.reviews(), []);
}

#[gpui_kit::test]
async fn number_keys_grade_and_show_the_next_card(cx: &mut TestAppContext) {
    let session = Session::start(cx, WORDS).await;
    session.run(cx, |window, cx| {
        for (key, word) in [("1", "Hund"), ("2", "Tür"), ("3", "Mädchen"), ("4", "oft")] {
            assert_eq!(text(window, "word"), word);
            window.press("space", cx);
            window.press(key, cx);
            absent(window, &BACK_ONLY);
        }
        assert_eq!(text(window, "word"), "Milch");
    });
    assert_eq!(
        session.reviews(),
        [("hund", 1), ("tuer", 2), ("maedchen", 3), ("oft", 4)]
            .map(|(word, grade)| (word.to_owned(), grade))
    );
}

#[gpui_kit::test]
async fn buttons_do_the_same_and_the_keys_still_work_after(cx: &mut TestAppContext) {
    let session = Session::start(cx, WORDS).await;
    session.run(cx, |window, cx| {
        for button in ["grade-again", "grade-hard", "grade-good", "grade-easy"] {
            window.click("flip", cx);
            window.click(button, cx);
        }
        assert_eq!(text(window, "word"), "Milch");
        window.click("retire", cx);
        window.click("confirm-cancel", cx);
        assert_eq!(text(window, "word"), "Milch");
        window.click("retire", cx);
        window.click("confirm-remove", cx);
        assert_eq!(text(window, "word"), "Hund");
        window.press("space", cx);
        window.press("3", cx);
    });
    assert_eq!(
        session.reviews().iter().map(|r| r.1).collect::<Vec<_>>(),
        [1, 2, 3, 4, 3]
    );
}

#[gpui_kit::test]
async fn grades_do_nothing_before_the_flip(cx: &mut TestAppContext) {
    let session = Session::start(cx, WORDS).await;
    session.run(cx, |window, cx| {
        for key in ["1", "2", "3", "4"] {
            window.press(key, cx);
        }
        assert_eq!(text(window, "word"), "Hund");
        absent(window, &BACK_ONLY);
    });
    assert_eq!(session.reviews(), []);
}

#[gpui_kit::test]
async fn holding_a_key_acts_once(cx: &mut TestAppContext) {
    let session = Session::start(cx, WORDS).await;
    session.run(cx, |window, cx| {
        let hold = |key, window: &mut Window, cx: &mut App| {
            window.key_down(key, false, cx);
            for _ in 0..3 {
                window.key_down(key, true, cx);
            }
            window.key_up(key, cx);
        };
        // A key held since before the flip must not count either.
        window.key_down("space", true, cx);
        absent(window, &BACK_ONLY);

        hold("space", window, cx);
        window.key_down("3", true, cx);
        assert_eq!(text(window, "translation"), "dog");
        hold("3", window, cx);
        assert_eq!(text(window, "word"), "Tür");
        hold("k", window, cx);
        window.key_down("enter", true, cx);
        assert_eq!(text(window, "word"), "Tür");
        hold("enter", window, cx);
        assert_eq!(text(window, "word"), "Mädchen");
    });
    assert_eq!(session.reviews().len(), 1);
}

#[gpui_kit::test]
async fn shortcuts_with_modifiers_are_left_alone(cx: &mut TestAppContext) {
    let session = Session::start(cx, WORDS).await;
    session.run(cx, |window, cx| {
        window.press("cmd-k", cx);
        window.press("cmd-space", cx);
        assert_eq!(text(window, "word"), "Hund");
        absent(window, &BACK_ONLY);
    });
}

#[gpui_kit::test]
async fn k_then_enter_removes_a_word_before_or_after_the_flip(cx: &mut TestAppContext) {
    let session = Session::start(cx, WORDS).await;
    session.run(cx, |window, cx| {
        remove(window, cx);
        assert_eq!(text(window, "word"), "Tür");
        window.press("space", cx);
        remove(window, cx);
        assert_eq!(text(window, "word"), "Mädchen");
        absent(window, &BACK_ONLY);

        for _ in 0..3 {
            remove(window, cx);
        }
        assert!(text(window, "all-retired").contains("every word"));
        absent(window, &["word", "flip", "retire"]);
        for key in ["space", "1", "k", "enter"] {
            window.press(key, cx);
        }
        assert!(window.find("all-retired").visible());
    });
    assert_eq!(session.reviews(), []);
}

#[gpui_kit::test]
async fn reopening_carries_on(cx: &mut TestAppContext) {
    let session = Session::start(cx, WORDS).await;
    session.run(cx, |window, cx| {
        remove(window, cx);
        window.press("space", cx);
        window.press("1", cx);
        assert_eq!(text(window, "word"), "Mädchen");
        window.remove_window();
    });

    let tool = vocab(session.dir.path(), words(WORDS), &session.clock);
    let session = Session {
        window: open(cx, tool).await,
        ..session
    };
    session.run(cx, |window, _| assert_eq!(text(window, "word"), "Mädchen"));
}

#[gpui_kit::test]
async fn the_card_stays_while_time_passes(cx: &mut TestAppContext) {
    let session = Session::start(cx, WORDS).await;
    session.run(cx, |window, cx| {
        window.press("space", cx);
        window.press("1", cx);
        assert_eq!(text(window, "word"), "Tür");
        session.clock.set(session.clock.get() + TimeDelta::hours(1));
        window.press("space", cx);
        assert_eq!(text(window, "word"), "Tür");
        window.press("3", cx);
        assert_eq!(text(window, "word"), "Hund");
    });
    assert_eq!(session.reviews()[1], ("tuer".into(), 3));
}

#[gpui_kit::test]
async fn missing_fields_leave_no_gaps(cx: &mut TestAppContext) {
    let session = Session::start(cx, WORDS).await;
    session.run(cx, |window, cx| {
        for _ in 0..3 {
            remove(window, cx);
        }
        for (word, article) in [("oft", None), ("Milch", Some("die"))] {
            window.press("space", cx);
            assert_eq!(text(window, "word"), word);
            assert_eq!(
                window
                    .try_find("article")
                    .map(|a| a.label().unwrap().to_owned()),
                article.map(str::to_owned)
            );
            assert!(window.find("translation").visible());
            absent(window, &["plural", "example", "example-english"]);
            window.press("3", cx);
        }
    });
}

#[gpui_kit::test]
async fn a_failed_save_keeps_the_card_and_says_so(cx: &mut TestAppContext) {
    let session = Session::start(cx, WORDS).await;
    let database = session.database();
    let rename = |from: &str, to: &str| {
        database
            .execute_batch(&format!("ALTER TABLE {from} RENAME TO {to}"))
            .unwrap()
    };
    rename("reviews", "reviews_gone");
    rename("retired", "retired_gone");
    session.run(cx, |window, cx| {
        remove(window, cx);
        assert_eq!(
            text(window, "save-error"),
            "Not saved, please try again. (no such table: retired)"
        );
        window.press("escape", cx);
        assert_eq!(text(window, "word"), "Hund");
        absent(window, &["save-error"]);

        window.press("space", cx);
        window.press("3", cx);
        assert!(text(window, "save-error").contains("reviews"));
        assert_eq!(text(window, "translation"), "dog");
    });

    rename("reviews_gone", "reviews");
    session.run(cx, |window, cx| {
        window.press("3", cx);
        assert_eq!(text(window, "word"), "Tür");
        absent(window, &["save-error"]);
    });
    assert_eq!(session.reviews(), [("hund".into(), 3)]);
}

#[gpui_kit::test]
async fn a_missing_word_list_shows_how_to_fetch_it(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().to_owned();
    let tool = vocab_tool::tool_with(move || vocab_tool::open_deck(&path));
    let window = open(cx, tool).await;
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(text(window, "open-error").contains("python3 scripts/fetch_words.py"));
        window.click("copy-command", cx);
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().unwrap(),
            "python3 scripts/fetch_words.py"
        );
        for key in ["space", "1", "k"] {
            window.press(key, cx);
        }
        assert!(window.find("open-error").visible());
    })
    .unwrap();
    assert!(!dir.path().join("progress.db").exists());
}

#[gpui_kit::test]
async fn broken_progress_is_shown_and_left_alone(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("progress.db");
    std::fs::write(&file, "this is not a database, not even slightly").unwrap();
    let window = open(cx, vocab(dir.path(), words(WORDS), &clock())).await;
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(text(window, "open-error").contains("Can't open progress"));
        absent(window, &["copy-command"]);
    })
    .unwrap();
    assert_eq!(
        std::fs::read_to_string(file).unwrap(),
        "this is not a database, not even slightly"
    );
}

#[gpui_kit::test]
async fn keys_work_after_clicking_around(cx: &mut TestAppContext) {
    let session = Session::start(cx, WORDS).await;
    session.run(cx, |window, cx| {
        let labelled = window.find_all_by_label("Vocab");
        let entry = labelled
            .iter()
            .map(|element| element.bounds())
            .min_by(|a, b| a.left().partial_cmp(&b.left()).unwrap())
            .unwrap();
        let card = window.find("card").bounds();
        let below_entry = point(entry.center().x, card.bottom() - px(20.));
        for (spot, word) in [
            (entry.center(), "Hund"),
            (below_entry, "Tür"),
            (card.center(), "Mädchen"),
        ] {
            window.pointer_down(spot, MouseButton::Left, cx);
            window.pointer_up(spot, MouseButton::Left, cx);
            assert_eq!(text(window, "word"), word);
            window.press("space", cx);
            window.press("3", cx);
        }
        assert_eq!(text(window, "word"), "oft");
    });
}

#[gpui_kit::test]
async fn removing_a_word_asks_first(cx: &mut TestAppContext) {
    let session = Session::start(cx, WORDS).await;
    session.run(cx, |window, cx| {
        for flipped in [false, true] {
            if flipped {
                window.press("space", cx);
            }
            let word = window.find("word").bounds();
            window.press("k", cx);
            assert_eq!(text(window, "confirm"), "Remove der Hund for good?");
            assert_eq!(window.find("word").bounds(), word, "the word moved");
            absent(window, &["flip", "grade-good"]);

            for key in ["k", "space", "1", "2", "3", "4"] {
                window.press(key, cx);
                assert_eq!(text(window, "word"), "Hund");
                assert_eq!(window.try_find("translation").is_some(), flipped);
                assert!(
                    window.find("confirm").visible(),
                    "{key} closed the question"
                );
            }

            window.press("escape", cx);
            absent(window, &["confirm", "confirm-remove", "confirm-cancel"]);
            assert_eq!(text(window, "word"), "Hund");
            assert_eq!(window.try_find("translation").is_some(), flipped);
        }
        window.press("enter", cx);
        assert_eq!(text(window, "word"), "Hund");
    });
    assert_eq!(session.reviews(), []);
    assert_eq!(session.retired(), 0);
}

#[gpui_kit::test]
async fn double_clicks_act_once(cx: &mut TestAppContext) {
    let session = Session::start(cx, WORDS).await;
    session.run(cx, |window, cx| {
        // Off centre, because the centre of "Show answer" is between two grades.
        let twice = || {
            ClickOptions::new()
                .with_count(2)
                .with_offset(point(px(20.), px(16.)))
        };
        for grade in ["grade-again", "grade-hard", "grade-good", "grade-easy"] {
            let word = text(window, "word");
            window.click_with_options("flip", twice(), cx);
            assert_eq!(text(window, "word"), word);
            assert!(window.find("translation").visible());
            window.click_with_options(grade, twice(), cx);
            assert_ne!(text(window, "word"), word);
            absent(window, &BACK_ONLY);
        }

        window.double_click("retire", cx);
        assert!(window.find("confirm").visible());
        window.double_click("confirm-cancel", cx);
        assert_eq!(text(window, "word"), "Milch");
        absent(window, &BACK_ONLY);
        window.click("retire", cx);
        window.double_click("confirm-remove", cx);
        assert_eq!(text(window, "word"), "Hund");
        absent(window, &BACK_ONLY);
    });
    assert_eq!(session.reviews().len(), 4);
    assert_eq!(session.retired(), 1);
}

#[gpui_kit::test]
async fn card_keys_work_while_the_sidebar_has_focus(cx: &mut TestAppContext) {
    let session = Session::start(cx, WORDS).await;
    session.run(cx, |window, cx| {
        let tab_to_sidebar = |window: &mut Window, cx: &mut App| {
            window.press("tab", cx);
            assert_eq!(window.find("vocab").focused(), Some(false));
        };
        window.press("space", cx);
        tab_to_sidebar(window, cx);
        window.press("3", cx);
        assert_eq!(text(window, "word"), "Tür");

        tab_to_sidebar(window, cx);
        remove(window, cx);
        assert_eq!(text(window, "word"), "Mädchen");

        // Space and Enter belong to the sidebar, which hands focus back.
        for key in ["space", "enter"] {
            tab_to_sidebar(window, cx);
            window.press(key, cx);
            absent(window, &BACK_ONLY);
            assert_eq!(window.find("vocab").focused(), Some(true));
        }

        window.press("k", cx);
        tab_to_sidebar(window, cx);
        window.press("enter", cx);
        assert_eq!(text(window, "word"), "Mädchen");
        tab_to_sidebar(window, cx);
        window.press("escape", cx);
        absent(window, &["confirm"]);
    });
    assert_eq!(session.reviews().len(), 1);
    assert_eq!(session.retired(), 1);
}

#[gpui_kit::test]
async fn a_locked_database_is_explained_once(cx: &mut TestAppContext) {
    let session = Session::start(cx, WORDS).await;
    let database = session.database();
    database.execute_batch("BEGIN IMMEDIATE").unwrap();
    session.run(cx, |window, cx| {
        window.press("space", cx);
        window.press("3", cx);
        assert_eq!(
            text(window, "save-error"),
            "Not saved, please try again. (database is locked)"
        );
        assert_eq!(text(window, "translation"), "dog");
    });
}

#[gpui_kit::test]
async fn a_list_with_no_usable_words_shows_how_to_fetch_it(cx: &mut TestAppContext) {
    let header = WORDS.lines().next().unwrap();
    for csv in [
        String::new(),
        format!("{header}\n"),
        format!("{header}\noft,oft,,,,,,1\n"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("words.csv"), &csv).unwrap();
        let path = dir.path().to_owned();
        let tool = vocab_tool::tool_with(move || vocab_tool::open_deck(&path));
        let window = open(cx, tool).await;
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let error = text(window, "open-error");
            assert!(error.contains("is empty"), "{csv:?}: {error}");
            assert!(error.contains("python3 scripts/fetch_words.py"), "{error}");
        })
        .unwrap();
    }
}

const NOW: &str = "\
id,word,article,plural,english,example_de,example_en,rank
jetzt,jetzt,,,now,Ich gehe jetzt.,I'm going now.,1
nun,nun,,,now,,,2
nunmehr,nunmehr,,,Now,,,3
";

fn labels(window: &Window) -> String {
    window
        .elements()
        .iter()
        .filter_map(|element| element.label().map(str::to_lowercase))
        .collect::<Vec<_>>()
        .join(" | ")
}

#[gpui_kit::test]
async fn seven_days_later_the_word_is_asked_from_english(cx: &mut TestAppContext) {
    let session = Session::start(cx, &WORDS.lines().take(2).collect::<Vec<_>>().join("\n")).await;
    session.run(cx, |window, cx| {
        assert_eq!(text(window, "direction"), "Say it in English");
        for _ in 0..2 {
            assert_eq!(text(window, "word"), "Hund");
            window.press("space", cx);
            window.press("3", cx);
        }
        absent(window, &["prompt"]);
        session.clock.set(session.clock.get() + TimeDelta::days(7));
        window.press("space", cx);
        window.press("3", cx);
        assert_eq!(text(window, "prompt"), "dog");
        assert_eq!(text(window, "direction"), "Say it in German");
        absent(window, &BACK_ONLY);
        absent(window, &["word", "same-english"]);
        let front = labels(window);
        for giveaway in ["hund", "der", "schläft"] {
            assert!(
                !front.split([' ', '|', '.']).any(|word| word == giveaway),
                "the front gives away {giveaway}: {front}"
            );
        }

        window.press("space", cx);
        assert_eq!(text(window, "direction"), "Say it in German");
        assert_eq!(text(window, "article"), "der");
        assert_eq!(text(window, "word"), "Hund");
        assert_eq!(text(window, "translation"), "dog");
        assert_eq!(text(window, "plural"), "Plural: Hunde");
        assert_eq!(text(window, "example"), "Der Hund schläft unter dem Tisch.");
        absent(window, &["prompt"]);
        window.press("4", cx);
        assert_eq!(text(window, "word"), "Hund");
        assert_eq!(text(window, "direction"), "Say it in English");
    });
    let directions: Vec<i64> = session
        .database()
        .prepare("SELECT direction FROM reviews ORDER BY id")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(directions, [1, 1, 1, 2]);
}

/// Grades each word Good, then again a week later, which unlocks them.
fn unlock_all(session: &Session, window: &mut Window, cx: &mut App, words: usize) {
    for _ in 0..words {
        window.press("space", cx);
        window.press("3", cx);
    }
    session.clock.set(session.clock.get() + TimeDelta::days(7));
    for _ in 0..words {
        window.press("space", cx);
        window.press("3", cx);
    }
}

#[gpui_kit::test]
async fn a_shared_english_says_which_word_is_wanted(cx: &mut TestAppContext) {
    let session = Session::start(cx, NOW).await;
    session.run(cx, |window, cx| {
        assert_eq!(text(window, "word"), "jetzt");
        absent(window, &["same-english"]);
        unlock_all(&session, window, cx, 3);
        assert_eq!(text(window, "prompt"), "now");
        assert_eq!(text(window, "same-english"), "Not: nun, nunmehr");

        window.press("space", cx);
        assert_eq!(text(window, "word"), "jetzt");
        absent(window, &["same-english"]);
    });
}

#[gpui_kit::test]
async fn removing_from_english_names_the_word_and_removes_both_directions(cx: &mut TestAppContext) {
    let session = Session::start(cx, NOW).await;
    session.run(cx, |window, cx| {
        unlock_all(&session, window, cx, 3);
        assert_eq!(text(window, "prompt"), "now");
        window.press("k", cx);
        assert_eq!(text(window, "confirm"), "Remove jetzt for good?");
        window.press("enter", cx);
        let mut answers = Vec::new();
        for _ in 0..2 {
            assert_eq!(text(window, "prompt").to_lowercase(), "now");
            assert!(
                text(window, "same-english").contains("jetzt"),
                "retired words still count"
            );
            window.press("space", cx);
            answers.push(text(window, "word"));
            window.press("3", cx);
        }
        answers.sort();
        assert_eq!(answers, ["nun", "nunmehr"]);
    });
    assert_eq!(session.retired(), 1);
}
