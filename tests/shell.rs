mod support;

use gpui_kit::{
    App, AppContext, Context, FocusHandle, Focusable, IntoElement, Render, TestAppContext,
    TestSupportExt, Window,
    component::IconName,
    div,
    prelude::*,
    test::{TestQueryExt, TestWindowExt},
};
use tempfile::TempDir;
use translat_ed::tool::{self, Tool, ToolView};

struct Other(FocusHandle);

impl ToolView for Other {}

impl Focusable for Other {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.0.clone()
    }
}

impl Render for Other {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("other")
            .test_support()
            .track_focus(&self.0)
            .size_full()
    }
}

fn sample_vocab(dir: &TempDir) -> Tool {
    support::vocab(
        dir.path(),
        support::words(support::WORDS),
        &support::clock(),
    )
}

#[gpui_kit::test]
async fn opens_on_vocab(cx: &mut TestAppContext) {
    assert_eq!(tool::all()[0].name, "Vocab");
    let dir = tempfile::tempdir().unwrap();
    cx.update(translat_ed::init);
    let (window, shell) = cx
        .update(|cx| translat_ed::open_window(vec![sample_vocab(&dir)], cx))
        .await
        .unwrap();

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("vocab").visible());
        assert_eq!(shell.read(cx).selected_tool(), "Vocab");
    })
    .unwrap();
}

#[gpui_kit::test]
async fn sidebar_switches_tools(cx: &mut TestAppContext) {
    cx.update(translat_ed::init);
    let dir = tempfile::tempdir().unwrap();
    let other = Tool::new("Other", IconName::Star, |_, cx| {
        cx.new(|cx| Other(cx.focus_handle()))
    });
    let tools = vec![sample_vocab(&dir), other];
    let (window, shell) = cx
        .update(|cx| translat_ed::open_window(tools, cx))
        .await
        .unwrap();

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let entry = window.find_by_label("Other").bounds().center();
        window.drag(entry, entry, cx);
        assert_eq!(shell.read(cx).selected_tool(), "Other");
        assert!(window.find("other").visible());
        assert_eq!(window.find("other").focused(), Some(true));
        assert!(window.try_find("vocab").is_none());
    })
    .unwrap();
}
