use gpui_kit::{
    AppContext, Context, IntoElement, Render, TestAppContext, TestSupportExt, Window,
    component::IconName,
    div,
    prelude::*,
    test::{TestQueryExt, TestWindowExt},
};
use translat_ed::tool::{self, Tool};

struct Other;

impl Render for Other {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().id("other").test_support().size_full()
    }
}

#[gpui_kit::test]
async fn opens_on_vocab(cx: &mut TestAppContext) {
    cx.update(translat_ed::init);
    let (window, shell) = cx
        .update(|cx| translat_ed::open_window(tool::all(), cx))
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
    let mut tools = tool::all();
    tools.push(Tool {
        name: "Other",
        icon: IconName::Star,
        build: |_, cx| cx.new(|_| Other).into(),
    });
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
        assert!(window.try_find("vocab").is_none());
    })
    .unwrap();
}
