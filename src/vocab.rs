use gpui_kit::{
    AppContext, Context, IntoElement, Render, Role, TestSupportExt, Window,
    component::{ActiveTheme, IconName},
    div,
    prelude::*,
};

use crate::tool::Tool;

pub fn tool() -> Tool {
    Tool {
        name: "Vocab",
        icon: IconName::BookOpen,
        build: |_, cx| cx.new(|_| Vocab).into(),
    }
}

struct Vocab;

impl Render for Vocab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("vocab")
            .role(Role::Main)
            .aria_label("Vocab")
            .test_support()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_color(cx.theme().muted_foreground)
            .child("Flashcards will appear here.")
    }
}
