//! Small view pieces the tools share.
use gpui_kit::{
    App, ClickEvent, Context, IntoElement, Role, SharedString, TestSupportExt, Window, div,
    prelude::*,
};

/// A piece of text that tests and screen readers can find.
pub fn field(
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

/// Ignores the rest of a double-click, which may land on a button that has just appeared.
pub fn on_first_click<V: 'static>(
    act: impl Fn(&mut V, &mut Context<V>) + 'static,
    cx: &mut Context<V>,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    cx.listener(move |this, event: &ClickEvent, _, cx| {
        if event.click_count() == 1 {
            act(this, cx);
        }
    })
}
