mod support;

use std::sync::Arc;

use gpui_kit::{
    AnyWindowHandle, App, AppContext, Entity, TestAppContext, Window,
    test::{TestQueryExt, TestWindowExt},
};
use support::{ENGLISH, FakeOcr, FakeTranslator, GERMAN, GERMAN_IMAGE};
use translat_ed::{
    capture::{self, Capture, NO_PERMISSION},
    shell::Shell,
};

struct Session {
    ocr: Arc<FakeOcr>,
    window: AnyWindowHandle,
    shell: Entity<Shell>,
    _dir: tempfile::TempDir,
}

impl Session {
    /// Opens on Vocab, with Translate second.
    async fn start(cx: &mut TestAppContext) -> Self {
        let translator = Arc::new(FakeTranslator::default());
        let ocr = Arc::new(FakeOcr::default());
        let dir = tempfile::tempdir().unwrap();
        let vocab = support::vocab(
            dir.path(),
            support::words(support::WORDS),
            &support::clock(),
        );
        cx.update(translat_ed::init);
        let tools = vec![vocab, support::translate_with(&translator, &ocr)];
        let (window, shell) = cx
            .update(|cx| translat_ed::open_window(tools, cx))
            .await
            .unwrap();
        Self {
            ocr,
            window,
            shell,
            _dir: dir,
        }
    }

    fn run<T>(&self, cx: &mut TestAppContext, test: impl FnOnce(&mut Window, &mut App) -> T) -> T {
        cx.update_window(self.window, |_, window, cx| {
            window.render_frame(cx);
            test(window, cx)
        })
        .unwrap()
    }

    fn capture(&self, cx: &mut TestAppContext, result: Capture) {
        let shell = self.shell.clone();
        self.run(cx, |window, cx| {
            shell.update(cx, |shell, cx| capture::show(result, shell, window, cx))
        });
        cx.run_until_parked();
    }

    fn selected(&self, cx: &mut TestAppContext) -> &'static str {
        cx.read(|cx| self.shell.read(cx).selected_tool())
    }
}

fn label(window: &Window, id: &'static str) -> String {
    let field = window.find(id);
    assert!(field.visible(), "{id} is hidden");
    field.label().unwrap().to_owned()
}

#[gpui_kit::test]
async fn a_capture_shows_its_german_and_english_in_translate(cx: &mut TestAppContext) {
    let session = Session::start(cx).await;
    assert_eq!(session.selected(cx), "Vocab");
    session.capture(cx, Capture::Image(GERMAN_IMAGE.to_vec()));
    assert_eq!(session.selected(cx), "Translate");
    session.run(cx, |window, _| {
        let input = window.find_by_label("Text to translate");
        assert_eq!(input.value().unwrap(), GERMAN);
        assert_eq!(label(window, "output"), ENGLISH);
        assert_eq!(label(window, "direction"), "DE → EN");
    });
    assert_eq!(*session.ocr.calls.lock().unwrap(), [GERMAN_IMAGE.to_vec()]);
}

#[gpui_kit::test]
async fn cancelling_leaves_the_app_as_it_was(cx: &mut TestAppContext) {
    let session = Session::start(cx).await;
    session.capture(cx, Capture::Cancelled);
    assert_eq!(session.selected(cx), "Vocab");
    session.run(cx, |window, _| {
        assert!(window.find("vocab").visible());
        assert!(window.try_find("translate").is_none());
    });
    assert!(session.ocr.calls.lock().unwrap().is_empty());
}

#[gpui_kit::test]
async fn missing_permission_explains_how_to_grant_it(cx: &mut TestAppContext) {
    let session = Session::start(cx).await;
    session.capture(cx, Capture::NoPermission);
    assert_eq!(session.selected(cx), "Translate");
    session.run(cx, |window, _| {
        assert_eq!(label(window, "error"), NO_PERMISSION);
    });
    assert!(session.ocr.calls.lock().unwrap().is_empty());
}

#[gpui_kit::test]
async fn a_failed_capture_says_why(cx: &mut TestAppContext) {
    let session = Session::start(cx).await;
    session.capture(cx, Capture::Failed("screencapture broke".into()));
    assert_eq!(session.selected(cx), "Translate");
    session.run(cx, |window, _| {
        assert_eq!(
            label(window, "error"),
            "Couldn't capture the screen: screencapture broke"
        );
    });
}

#[test]
fn the_hotkey_maps_to_carbon_codes() {
    // T is ANSI key 17. Carbon's cmd, option and control bits are 0x100, 0x800 and 0x1000.
    assert_eq!(capture::carbon_hotkey(capture::HOTKEY), Some((17, 0x1900)));
    assert_eq!(capture::carbon_hotkey("shift-cmd-a"), Some((0, 0x300)));
    assert_eq!(capture::carbon_hotkey("cmd-f13"), None);
}
