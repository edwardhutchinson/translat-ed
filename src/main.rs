use gpui_kit::{Menu, MenuItem};
use translat_ed::{Quit, capture, tool};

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
            let opening = translat_ed::open_window(tool::all(), cx);
            cx.spawn(async move |cx| {
                let listening = async {
                    let (window, shell) = opening.await?;
                    capture::listen(window, shell.downgrade(), cx).await
                };
                // GPUI's log has no output here, and the app works without the hotkey.
                if let Err(error) = listening.await {
                    eprintln!("Screen capture is off: {error:#}");
                }
            })
            .detach();
            cx.activate(true);
        });
}
