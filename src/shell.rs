use gpui_kit::{
    AnyView, Context, IntoElement, Render, Subscription, Window,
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
    tools: Vec<(Tool, AnyView)>,
    selected: usize,
    _appearance: Subscription,
}

impl Shell {
    pub fn new(tools: Vec<Tool>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let tools = tools
            .into_iter()
            .map(|tool| {
                let view = (tool.build)(window, cx);
                (tool, view)
            })
            .collect();
        Theme::sync_system_appearance(Some(window), cx);
        let appearance = cx.observe_window_appearance(window, |_, window, cx| {
            Theme::sync_system_appearance(Some(window), cx);
        });
        Self {
            tools,
            selected: 0,
            _appearance: appearance,
        }
    }

    pub fn selected_tool(&self) -> &'static str {
        self.tools[self.selected].0.name
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = self.tools.iter().enumerate().map(|(ix, (tool, _))| {
            SidebarMenuItem::new(tool.name)
                .id(tool.name)
                .icon(tool.icon.clone())
                .active(ix == self.selected)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.selected = ix;
                    cx.notify();
                }))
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
