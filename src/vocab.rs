//! Endless flashcards in both directions, graded by the learner.
pub mod study;

use std::path::Path;

use anyhow::{Error, Result};
use chrono::Utc;
use gpui_kit::{
    App, AppContext, ClickEvent, Context, FocusHandle, Focusable, Hsla, IntoElement, KeyDownEvent,
    Render, Role, SharedString, TestSupportExt, Window,
    component::{
        ActiveTheme, Disableable, IconName, Sizable, StyledExt,
        button::{Button, ButtonVariants},
        clipboard::Clipboard,
        kbd::Kbd,
    },
    div,
    prelude::*,
    px, relative, rgb,
};

use crate::{
    data_dir,
    deck::{Deck, Direction, Flashcard, Grade},
    tool::{Tool, ToolView},
    words::{self, FETCH_COMMAND, Gender, Word},
};
use study::Study;

struct GradeButton {
    grade: Grade,
    key: &'static str,
    id: &'static str,
    label: &'static str,
}

const GRADES: [GradeButton; 4] = [
    GradeButton {
        grade: Grade::Again,
        key: "1",
        id: "grade-again",
        label: "Again",
    },
    GradeButton {
        grade: Grade::Hard,
        key: "2",
        id: "grade-hard",
        label: "Hard",
    },
    GradeButton {
        grade: Grade::Good,
        key: "3",
        id: "grade-good",
        label: "Good",
    },
    GradeButton {
        grade: Grade::Easy,
        key: "4",
        id: "grade-easy",
        label: "Easy",
    },
];

pub fn tool() -> Tool {
    tool_with(|| open_deck(&data_dir()))
}

/// The Vocab tool with a deck from elsewhere.
pub fn tool_with(open: impl Fn() -> Result<Deck> + 'static) -> Tool {
    Tool::new("Vocab", IconName::BookOpen, move |_, cx| {
        let deck = open();
        cx.new(|cx| Vocab::new(deck, cx))
    })
}

/// Opens the word list and progress saved in the data folder.
pub fn open_deck(data_dir: &Path) -> Result<Deck> {
    Deck::open(data_dir, words::load(data_dir)?, Utc::now)
}

struct Vocab {
    study: Result<Study>,
    focus: FocusHandle,
}

impl Vocab {
    fn new(deck: Result<Deck>, cx: &mut Context<Self>) -> Self {
        Self {
            study: deck.map(Study::new),
            focus: cx.focus_handle(),
        }
    }

    fn act(&mut self, act: impl FnOnce(&mut Study), cx: &mut Context<Self>) {
        if let Ok(study) = &mut self.study {
            act(study);
            cx.notify();
        }
    }

    fn render_card(&self, card: &Flashcard, flipped: bool, cx: &App) -> impl IntoElement {
        let word = &card.word;
        let color = match word.gender {
            Some(gender) if flipped => gender_color(gender, cx),
            _ => cx.theme().foreground,
        };
        let article = word.gender.filter(|_| flipped).map(Gender::article);
        let shows_english = !flipped && card.direction == Direction::EnglishToGerman;
        let top_text = top_text(card, flipped);
        let size = word_size(&top_text);

        div()
            .id("card")
            .role(Role::Group)
            .aria_label(if flipped { "Card back" } else { "Card front" })
            .test_support()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .min_h(relative(0.35))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .justify_end()
                    .items_center()
                    .child(
                        field("direction", direction_label(card.direction))
                            .text_sm()
                            .text_color(cx.theme().muted_foreground),
                    )
                    // The article's line is always there, so the word never moves.
                    .child(
                        div()
                            .h(px(32.))
                            .text_size(px(22.))
                            .text_color(color)
                            .children(article.map(|article| field("article", article))),
                    )
                    .child(
                        field(if shows_english { "prompt" } else { "word" }, top_text)
                            .w_full()
                            .text_center()
                            .font_semibold()
                            .text_color(color)
                            .text_size(size)
                            .line_height(relative(1.2)),
                    ),
            )
            .when(flipped, |card| card.child(render_details(word, cx)))
            .when(shows_english && !card.same_english.is_empty(), |this| {
                this.child(
                    field(
                        "same-english",
                        format!("Not: {}", card.same_english.join(", ")),
                    )
                    .w_full()
                    .pt_3()
                    .text_center()
                    .text_color(cx.theme().muted_foreground),
                )
            })
    }

    fn render_controls(&self, study: &Study, cx: &mut Context<Self>) -> impl IntoElement {
        let controls = div()
            .flex_none()
            .h(px(36.))
            .flex()
            .items_center()
            .justify_center()
            .gap_2();
        if let Some(card) = study.card().filter(|_| study.confirming()) {
            // An English front hasn't shown the German yet, so name the word being removed.
            let question = format!("Remove {} for good?", card.word.with_article());
            return controls
                .child(
                    // Only the longest words in the smallest window get cut short.
                    field("confirm", question).min_w_0().truncate().text_sm(),
                )
                .child(
                    key_button("confirm-remove", "Remove", "Enter")
                        .danger()
                        .on_click(on_first_click(Study::retire, cx)),
                )
                .child(
                    key_button("confirm-cancel", "Cancel", "Esc")
                        .on_click(on_first_click(Study::cancel_retire, cx)),
                );
        }
        if !study.flipped() {
            return controls.child(
                key_button("flip", "Show answer", "Space")
                    .on_click(on_first_click(Study::flip, cx)),
            );
        }
        controls.children(GRADES.map(|button| {
            key_button(button.id, button.label, button.key)
                .on_click(on_first_click(move |study| study.grade(button.grade), cx))
        }))
    }
}

impl ToolView for Vocab {
    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(study) = &self.study else {
            return;
        };
        if study.card().is_none() || event.keystroke.modifiers.modified() {
            return;
        }
        let confirming = study.confirming();
        let key = event.keystroke.key.as_str();
        let grade = GRADES.iter().find(|button| button.key == key);
        let is_card_key = grade.is_some()
            || matches!(key, "space" | "k")
            || confirming && matches!(key, "enter" | "escape");
        if !is_card_key {
            return;
        }
        cx.stop_propagation();
        if event.is_held {
            return;
        }
        // Otherwise the next Space or Enter would go to the sidebar.
        window.focus(&self.focus, cx);
        self.act(
            |study| match (key, grade) {
                ("enter", _) => study.retire(),
                ("escape", _) => study.cancel_retire(),
                _ if confirming => {}
                ("space", _) => study.flip(),
                (_, Some(button)) => study.grade(button.grade),
                _ => study.ask_to_retire(),
            },
            cx,
        );
    }
}

impl Focusable for Vocab {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Vocab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = div()
            .id("vocab")
            .role(Role::Main)
            .aria_label("Vocab")
            .test_support()
            .track_focus(&self.focus)
            .size_full()
            .p_6()
            .flex()
            .flex_col()
            .gap_4();

        let study = match &self.study {
            Ok(study) => study,
            Err(error) => {
                return view.child(message(
                    "open-error",
                    "Can't open your cards",
                    format!("{}\n\nReopen translat-ed to try again.", explain(error)),
                    cx,
                ));
            }
        };
        let Some(card) = study.card() else {
            return view.child(message(
                "all-retired",
                "No words left",
                "You've marked every word as known.",
                cx,
            ));
        };

        view.child(
            div().flex_none().flex().justify_end().child(
                key_button("retire", "I already know this", "K")
                    .ghost()
                    .small()
                    .disabled(study.confirming())
                    .on_click(on_first_click(Study::ask_to_retire, cx)),
            ),
        )
        .child(self.render_card(card, study.flipped(), cx))
        .children(study.save_error().map(|error| {
            field(
                "save-error",
                format!("Not saved, please try again. ({})", explain(error)),
            )
            .role(Role::Alert)
            .flex_none()
            .w_full()
            .text_sm()
            .text_center()
            .text_color(cx.theme().red)
        }))
        .child(self.render_controls(study, cx))
    }
}

fn render_details(word: &Word, cx: &App) -> impl IntoElement {
    let muted = cx.theme().muted_foreground;
    let line = |id, text: &str| field(id, text.to_owned()).w_full().text_center();

    div()
        .id("details")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .pt_3()
        .line_height(relative(1.35))
        .flex()
        .flex_col()
        .items_center()
        .child(
            div()
                .w_full()
                .max_w(px(560.))
                .flex()
                .flex_col()
                .children(
                    word.english
                        .as_deref()
                        .map(|english| line("translation", english).text_size(px(20.))),
                )
                .children(word.plural.as_deref().map(|plural| {
                    line("plural", &format!("Plural: {plural}"))
                        .pt_1()
                        .text_color(muted)
                }))
                .children(
                    word.example
                        .as_deref()
                        .map(|example| line("example", example).pt_4()),
                )
                .children(word.example_english.as_deref().map(|example| {
                    line("example-english", example)
                        .pt_1()
                        .text_sm()
                        .text_color(muted)
                })),
        )
}

/// A piece of text that tests and screen readers can find.
fn field(
    id: &'static str,
    text: impl Into<SharedString>,
) -> impl IntoElement + StatefulInteractiveElement + Styled {
    let text = text.into();
    div()
        .id(id)
        .role(Role::Label)
        .aria_label(text.clone())
        .test_support()
        .child(text)
}

fn message(
    id: &'static str,
    title: &'static str,
    body: impl Into<SharedString>,
    cx: &App,
) -> impl IntoElement {
    let body = body.into();
    div()
        .id(id)
        .role(Role::Alert)
        .aria_label(format!("{title}. {body}"))
        .test_support()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .child(div().text_lg().font_semibold().child(title))
        .child(
            div()
                .w_full()
                .max_w(px(560.))
                .text_center()
                .text_color(cx.theme().muted_foreground)
                .child(body.clone()),
        )
        .when(body.contains(FETCH_COMMAND), |message| {
            message.child(
                Clipboard::new("copy-command")
                    .label("Copy command")
                    .value(FETCH_COMMAND),
            )
        })
}

/// Ignores the rest of a double-click, which may land on a button that has just appeared.
fn on_first_click(
    act: impl Fn(&mut Study) + 'static,
    cx: &mut Context<Vocab>,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    cx.listener(move |this, event: &ClickEvent, _, cx| {
        if event.click_count() == 1 {
            this.act(&act, cx);
        }
    })
}

/// The error and its causes, each said once.
fn explain(error: &Error) -> String {
    let mut causes = Vec::new();
    for cause in error.chain() {
        causes.push(cause.to_string());
        // SQLite errors already include their cause.
        if cause.is::<rusqlite::Error>() {
            break;
        }
    }
    causes.join(": ")
}

/// Not a Tab stop, because Space would then press the button as well as flip the card.
fn key_button(id: &'static str, label: &'static str, key: &'static str) -> Button {
    Button::new(id)
        .label(label)
        .child(Kbd::label(key))
        .tab_stop(false)
}

/// In text, not colour, so it's clear without the gender colours.
fn direction_label(direction: Direction) -> &'static str {
    match direction {
        Direction::GermanToEnglish => "Say it in English",
        Direction::EnglishToGerman => "Say it in German",
    }
}

fn top_text(card: &Flashcard, flipped: bool) -> SharedString {
    match (card.direction, &card.word.english) {
        (Direction::EnglishToGerman, Some(english)) if !flipped => english.clone().into(),
        _ => card.word.german.clone().into(),
    }
}

/// Shrinks long words so each fits on one line in the smallest window, and long phrases so
/// they take two or three lines at most.
fn word_size(text: &str) -> gpui_kit::Pixels {
    let longest = text
        .split_whitespace()
        .map(|part| part.chars().count())
        .max()
        .unwrap_or(0);
    let size: f32 = match longest {
        0..=12 => 48.,
        13..=18 => 36.,
        19..=24 => 28.,
        _ => 22.,
    };
    let total = text.chars().count();
    px(size.min(match total {
        0..=24 => 48.,
        25..=40 => 28.,
        _ => 22.,
    }))
}

/// A common convention for learners: der is blue, die is red, das is green.
fn gender_color(gender: Gender, cx: &App) -> Hsla {
    match gender {
        Gender::Der => cx.theme().blue,
        Gender::Die => cx.theme().red,
        // The light theme's green is too pale to read on white.
        Gender::Das if !cx.theme().is_dark() => rgb(0x15803d).into(),
        Gender::Das => cx.theme().green,
    }
}
