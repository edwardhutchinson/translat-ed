//! Renders each screen to `target/screenshots/` with no visible window.
use std::{path::Path, sync::Arc};

use gpui_kit::{
    HeadlessAppContext,
    assets::Assets,
    component::{Theme, ThemeMode},
    platform,
    test::TestWindowExt,
};
use translat_ed::tool;

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/screenshots");
    std::fs::create_dir_all(&dir).unwrap();

    let mut images = Vec::new();
    for (name, mode) in [
        ("vocab-light", ThemeMode::Light),
        ("vocab-dark", ThemeMode::Dark),
    ] {
        let mut cx = HeadlessAppContext::with_platform(
            platform::current_platform(true).text_system(),
            Arc::new(Assets),
            platform::current_headless_renderer,
        );
        cx.update(translat_ed::init);
        let opening = cx.update(|cx| translat_ed::open_window(tool::all(), cx));
        cx.run_until_parked();
        let window = cx.update(|cx| cx.windows()[0]);
        drop(opening);
        cx.update(|cx| Theme::change(mode, None, cx));
        cx.update_window(window, |_, window, cx| window.render_frame(cx))
            .unwrap();

        let image = cx.capture_screenshot(window).unwrap();
        let first = image.get_pixel(0, 0);
        assert!(
            image.pixels().any(|pixel| pixel != first),
            "{name} is blank"
        );
        let path = dir.join(format!("{name}.png"));
        image.save(&path).unwrap();
        println!("{}", path.display());
        images.push(image);
    }
    assert!(images[0] != images[1], "light and dark look the same");
}
