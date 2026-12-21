use std::rc::Rc;

use gpui_kit::{
    AnyView, App, Context, Entity, FocusHandle, Focusable, KeyDownEvent, Render, Window,
    component::IconName,
};

use crate::{translate, vocab};

type Build = dyn Fn(&mut Window, &mut App) -> OpenTool;
type OnKey = dyn Fn(&KeyDownEvent, &mut Window, &mut App);

/// A learning tool with its own sidebar entry.
#[derive(Clone)]
pub struct Tool {
    pub name: &'static str,
    pub icon: IconName,
    build: Rc<Build>,
}

/// What a tool shows. It gets keyboard focus whenever the tool is selected.
pub trait ToolView: Render + Focusable {
    /// Gets every key press the sidebar doesn't use while the tool is showing.
    fn on_key(&mut self, _: &KeyDownEvent, _: &mut Window, _: &mut Context<Self>) {}
}

/// A tool's view, as the shell sees it.
pub(crate) struct OpenTool {
    pub name: &'static str,
    pub icon: IconName,
    pub view: AnyView,
    pub focus: FocusHandle,
    pub on_key: Rc<OnKey>,
}

impl Tool {
    pub fn new<V: ToolView>(
        name: &'static str,
        icon: IconName,
        build: impl Fn(&mut Window, &mut App) -> Entity<V> + 'static,
    ) -> Self {
        Self {
            name,
            icon: icon.clone(),
            build: Rc::new(move |window, cx| {
                let view = build(window, cx);
                OpenTool {
                    name,
                    icon: icon.clone(),
                    focus: view.focus_handle(cx),
                    view: view.clone().into(),
                    on_key: Rc::new(move |event, window, cx| {
                        view.update(cx, |view, cx| view.on_key(event, window, cx))
                    }),
                }
            }),
        }
    }

    pub(crate) fn open(&self, window: &mut Window, cx: &mut App) -> OpenTool {
        (self.build)(window, cx)
    }
}

/// Every tool in sidebar order. The first one opens on launch.
pub fn all() -> Vec<Tool> {
    vec![vocab::tool(), translate::tool()]
}
