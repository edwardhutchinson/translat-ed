use gpui_kit::{Menu, MenuItem, TaskExt};
use translat_ed::{Quit, tool};

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            translat_ed::init(cx);
            cx.set_menus(vec![
                Menu::new("translat-ed").items([MenuItem::action("Quit translat-ed", Quit)]),
            ]);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            translat_ed::open_window(tool::all(), cx).detach_and_log_err(cx);
            cx.activate(true);
        });
}
