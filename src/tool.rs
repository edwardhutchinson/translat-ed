use std::rc::Rc;

use gpui_kit::{AnyView, App, Entity, FocusHandle, Focusable, Render, Window, component::IconName};

use crate::vocab;

type Build = dyn Fn(&mut Window, &mut App) -> (AnyView, FocusHandle);

/// A learning tool with its own sidebar entry.
#[derive(Clone)]
pub struct Tool {
    pub name: &'static str,
    pub icon: IconName,
    pub(crate) build: Rc<Build>,
}

impl Tool {
    /// The view gets keyboard focus whenever the tool is selected.
    pub fn new<V: Render + Focusable>(
        name: &'static str,
        icon: IconName,
        build: impl Fn(&mut Window, &mut App) -> Entity<V> + 'static,
    ) -> Self {
        Self {
            name,
            icon,
            build: Rc::new(move |window, cx| {
                let view = build(window, cx);
                let focus = view.focus_handle(cx);
                (view.into(), focus)
            }),
        }
    }
}

/// Every tool in sidebar order. The first one opens on launch.
pub fn all() -> Vec<Tool> {
    vec![vocab::tool()]
}
