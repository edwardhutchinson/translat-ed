use gpui_kit::{
    AnyView, Context, FocusHandle, IntoElement, Render, Subscription, Window,
    component::{
        ActiveTheme, Theme,
        sidebar::{Sidebar, SidebarCollapsible, SidebarMenu, SidebarMenuItem},
    },
    div,
    prelude::*,
    px,
};

use crate::tool::Tool;

/// The main window: a sidebar of tools beside the selected tool.
pub struct Shell {
    tools: Vec<(Tool, AnyView, FocusHandle)>,
    selected: usize,
    _appearance: Subscription,
}

impl Shell {
    pub fn new(tools: Vec<Tool>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let tools = tools
            .into_iter()
            .map(|tool| {
                let (view, focus) = (tool.build)(window, cx);
                (tool, view, focus)
            })
            .collect();
        Theme::sync_system_appearance(Some(window), cx);
        let appearance = cx.observe_window_appearance(window, |_, window, cx| {
            Theme::sync_system_appearance(Some(window), cx);
        });
        let mut shell = Self {
            tools,
            selected: 0,
            _appearance: appearance,
        };
        shell.select(0, window, cx);
        shell
    }

    fn select(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = ix;
        // Key presses only reach the focused view.
        window.focus(&self.tools[ix].2, cx);
        cx.notify();
    }

    pub fn selected_tool(&self) -> &'static str {
        self.tools[self.selected].0.name
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = self.tools.iter().enumerate().map(|(ix, (tool, ..))| {
            SidebarMenuItem::new(tool.name)
                .id(tool.name)
                .icon(tool.icon.clone())
                .active(ix == self.selected)
                .on_click(cx.listener(move |this, _, window, cx| this.select(ix, window, cx)))
        });

        div()
            .size_full()
            .flex()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                Sidebar::new("sidebar")
                    .collapsible(SidebarCollapsible::None)
                    .w(px(168.))
                    .child(SidebarMenu::new().children(items)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(self.tools[self.selected].1.clone()),
            )
    }
}
