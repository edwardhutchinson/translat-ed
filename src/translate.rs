//! Paste German or English, get the other language back.
pub mod pane;

use std::sync::Arc;

use gpui_kit::{
    App, AppContext, ClickEvent, Context, Entity, FocusHandle, Focusable, IntoElement,
    KeyDownEvent, Keystroke, Render, Role, SharedString, TestSupportExt, Window,
    component::{
        ActiveTheme, IconName, Sizable, StyledExt,
        button::{Button, ButtonVariants},
        clipboard::Clipboard,
        input::{Textarea, TextareaState},
        kbd::Kbd,
    },
    div,
    prelude::*,
    px,
};

use crate::{
    tool::{Tool, ToolView},
    translator::{Translator, apple::AppleTranslator},
};
use pane::{Job, Output, Pane};

const SHORTCUT: &str = "cmd-enter";

pub fn tool() -> Tool {
    tool_with(Arc::new(AppleTranslator))
}

/// The Translate tool with a translator from elsewhere.
pub fn tool_with(translator: Arc<dyn Translator>) -> Tool {
    Tool::new("Translate", IconName::Globe, move |window, cx| {
        let translator = translator.clone();
        cx.new(|cx| Translate::new(translator, window, cx))
    })
}

struct Translate {
    translator: Arc<dyn Translator>,
    input: Entity<TextareaState>,
    pane: Pane,
}

impl Translate {
    fn new(translator: Arc<dyn Translator>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input =
            cx.new(|cx| TextareaState::new(window, cx).placeholder("Paste German or English text"));
        Self {
            translator,
            input,
            pane: Pane::default(),
        }
    }

    fn translate(&mut self, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value();
        let job = self.pane.start(&text, None);
        self.run(job, cx);
    }

    fn swap(&mut self, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value();
        let job = self.pane.swap(&text);
        self.run(job, cx);
    }

    fn run(&mut self, job: Option<Job>, cx: &mut Context<Self>) {
        let Some(Job {
            id,
            text,
            direction,
        }) = job
        else {
            return;
        };
        cx.notify();
        let translator = self.translator.clone();
        let work = cx.background_spawn(async move { translator.translate(&text, direction) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| {
                this.pane.finish(id, result);
                cx.notify();
            })
        })
        .detach();
    }

    fn render_output(&self, cx: &App) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let body = match self.pane.output() {
            Output::Empty => field("output-empty", "The translation shows here.")
                .text_color(muted)
                .into_any_element(),
            Output::Translating => field("translating", "Translating…")
                .text_color(muted)
                .into_any_element(),
            Output::Done(translation) => {
                field("output", translation.text.clone()).into_any_element()
            }
            Output::Failed(error) => field("error", error.clone())
                .role(Role::Alert)
                .text_color(cx.theme().red)
                .into_any_element(),
        };
        div()
            .id("output-pane")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px_3()
            .py_2()
            .text_sm()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().secondary)
            .child(body)
    }

    fn render_output_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let done = match self.pane.output() {
            Output::Done(translation) => Some(translation),
            _ => None,
        };
        toolbar()
            .children(done.map(|translation| {
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(field("direction", translation.direction().to_string()).font_semibold())
                    .child(
                        Button::new("swap")
                            .label("Swap")
                            .ghost()
                            .small()
                            .on_click(on_first_click(Self::swap, cx)),
                    )
            }))
            .child(div().flex_1())
            .children(done.map(|translation| {
                Clipboard::new("copy")
                    .label("Copy")
                    .value(translation.text.clone())
            }))
    }
}

impl ToolView for Translate {
    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let shortcut = Keystroke::parse(SHORTCUT).unwrap();
        let keystroke = &event.keystroke;
        if keystroke.key != shortcut.key || keystroke.modifiers != shortcut.modifiers {
            return;
        }
        cx.stop_propagation();
        if !event.is_held {
            self.translate(cx);
        }
    }
}

/// The text box, so text can be pasted as soon as the tool opens.
impl Focusable for Translate {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Render for Translate {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let translating = self.pane.output() == &Output::Translating;
        let input = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                toolbar().child(div().flex_1()).child(
                    Button::new("translate-button")
                        .label("Translate")
                        .child(Kbd::new(Keystroke::parse(SHORTCUT).unwrap()))
                        .primary()
                        .small()
                        .loading(translating)
                        .on_click(on_first_click(Self::translate, cx)),
                ),
            )
            .child(
                Textarea::new(&self.input)
                    .aria_label("Text to translate")
                    .flex_1()
                    .min_h_0()
                    .h_full(),
            );
        let output = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.render_output_bar(cx))
            .child(self.render_output(cx));

        div()
            .id("translate")
            .role(Role::Main)
            .aria_label("Translate")
            .test_support()
            .size_full()
            .p_6()
            .flex()
            .gap_4()
            .child(input)
            .child(output)
    }
}

fn toolbar() -> gpui_kit::Div {
    div().flex_none().h(px(32.)).flex().items_center().gap_2()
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

/// Ignores the rest of a double-click.
fn on_first_click(
    act: fn(&mut Translate, &mut Context<Translate>),
    cx: &mut Context<Translate>,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    cx.listener(move |this, event: &ClickEvent, _, cx| {
        if event.click_count() == 1 {
            act(this, cx);
        }
    })
}
