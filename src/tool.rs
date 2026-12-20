use gpui_kit::{AnyView, App, Window, component::IconName};

use crate::vocab;

/// A learning tool with its own sidebar entry.
#[derive(Clone)]
pub struct Tool {
    pub name: &'static str,
    pub icon: IconName,
    pub build: fn(&mut Window, &mut App) -> AnyView,
}

/// Every tool in sidebar order. The first one opens on launch.
pub fn all() -> Vec<Tool> {
    vec![vocab::tool()]
}
