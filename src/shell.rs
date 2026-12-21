use gpui_kit::{
    Context, Entity, IntoElement, Render, Subscription, Window,
    component::{
        ActiveTheme, Theme,
        sidebar::{Sidebar, SidebarCollapsible, SidebarMenu, SidebarMenuItem},
    },
    div,
    prelude::*,
    px,
};

use crate::tool::{OpenTool, Tool};

/// The main window: a sidebar of tools beside the selected tool.
pub struct Shell {
    tools: Vec<OpenTool>,
    selected: usize,
    _appearance: Subscription,
}

impl Shell {
    pub fn new(tools: Vec<Tool>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let tools = tools.iter().map(|tool| tool.open(window, cx)).collect();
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
        window.focus(&self.tools[ix].focus, cx);
        cx.notify();
    }

    /// Selects the first tool whose view is a `V`, and returns its view.
    pub fn show_tool<V: 'static>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<V>> {
        let (ix, view) = self
            .tools
            .iter()
            .enumerate()
            .find_map(|(ix, tool)| Some((ix, tool.view.clone().downcast::<V>().ok()?)))?;
        self.select(ix, window, cx);
        Some(view)
    }

    pub fn selected_tool(&self) -> &'static str {
        self.tools[self.selected].name
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = self.tools.iter().enumerate().map(|(ix, tool)| {
            SidebarMenuItem::new(tool.name)
                .id(tool.name)
                .icon(tool.icon.clone())
                .active(ix == self.selected)
                .on_click(cx.listener(move |this, _, window, cx| this.select(ix, window, cx)))
        });

        let selected = &self.tools[self.selected];
        let on_key = selected.on_key.clone();

        div()
            // Here, not in the tool, so keys also arrive while the sidebar has focus.
            .on_key_down(move |event, window, cx| on_key(event, window, cx))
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
                    .child(selected.view.clone()),
            )
    }
}
