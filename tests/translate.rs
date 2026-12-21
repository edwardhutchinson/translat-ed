mod support;

use std::sync::Arc;

use gpui_kit::{
    AnyWindowHandle, App, AppContext, ClipboardItem, Image, ImageFormat, TestAppContext, Window,
    test::{TestQueryExt, TestWindowExt},
};
use support::{BLANK_IMAGE, ENGLISH, FakeOcr, FakeTranslator, GERMAN, GERMAN_IMAGE};
use translat_ed::translator::{Direction, Language};

struct Session {
    translator: Arc<FakeTranslator>,
    ocr: Arc<FakeOcr>,
    window: AnyWindowHandle,
}

impl Session {
    async fn start(cx: &mut TestAppContext) -> Self {
        let translator = Arc::new(FakeTranslator::default());
        let ocr = Arc::new(FakeOcr::default());
        cx.update(translat_ed::init);
        let tool = support::translate_with(&translator, &ocr);
        let window = cx
            .update(|cx| translat_ed::open_window(vec![tool], cx))
            .await
            .unwrap()
            .0;
        Self {
            translator,
            ocr,
            window,
        }
    }

    fn run<T>(&self, cx: &mut TestAppContext, test: impl FnOnce(&mut Window, &mut App) -> T) -> T {
        cx.update_window(self.window, |_, window, cx| {
            window.render_frame(cx);
            test(window, cx)
        })
        .unwrap()
    }

    /// Types the text, starts translating and waits for the result.
    fn translate(&self, cx: &mut TestAppContext, text: &str) {
        self.run(cx, |window, cx| {
            window.input(text, cx);
            window.press("cmd-enter", cx);
        });
        cx.run_until_parked();
    }

    /// Puts the item on the clipboard, presses ⌘V and lets the work finish.
    fn paste(&self, cx: &mut TestAppContext, item: ClipboardItem) {
        cx.write_to_clipboard(item);
        self.run(cx, |window, cx| window.press("cmd-v", cx));
        cx.run_until_parked();
    }

    fn directions(&self) -> Vec<Option<Direction>> {
        let calls = self.translator.calls.lock().unwrap();
        calls
            .iter()
            .map(|(_, direction)| direction.clone())
            .collect()
    }
}

fn text(window: &Window, id: &'static str) -> String {
    let field = window.find(id);
    assert!(field.visible(), "{id} is hidden");
    field.label().unwrap().to_owned()
}

fn input(window: &Window) -> String {
    window
        .find_by_label("Text to translate")
        .value()
        .unwrap()
        .to_owned()
}

#[gpui_kit::test]
async fn cmd_enter_translates_german_to_english(cx: &mut TestAppContext) {
    let session = Session::start(cx).await;
    session.run(cx, |window, cx| {
        assert!(window.find("output-empty").visible());
        assert!(window.try_find("copy").is_none());
        window.input(GERMAN, cx);
        assert!(
            window.try_find("translating").is_none(),
            "translated while typing"
        );
        window.press("cmd-enter", cx);
        assert_eq!(text(window, "translating"), "Translating…");
    });
    cx.run_until_parked();
    session.run(cx, |window, _| {
        assert_eq!(text(window, "output"), ENGLISH);
        assert_eq!(text(window, "direction"), "DE → EN");
        assert_eq!(input(window), GERMAN);
    });
    assert_eq!(session.directions(), [None]);
}

#[gpui_kit::test]
async fn english_goes_to_german(cx: &mut TestAppContext) {
    let session = Session::start(cx).await;
    session.translate(cx, ENGLISH);
    session.run(cx, |window, _| {
        assert_eq!(text(window, "output"), GERMAN);
        assert_eq!(text(window, "direction"), "EN → DE");
    });
}

#[gpui_kit::test]
async fn the_button_translates_too(cx: &mut TestAppContext) {
    let session = Session::start(cx).await;
    session.run(cx, |window, cx| {
        window.input(GERMAN, cx);
        window.click("translate-button", cx);
    });
    cx.run_until_parked();
    session.run(cx, |window, _| assert_eq!(text(window, "output"), ENGLISH));
}

#[gpui_kit::test]
async fn swap_reruns_the_other_way(cx: &mut TestAppContext) {
    let session = Session::start(cx).await;
    session.translate(cx, GERMAN);
    session.run(cx, |window, cx| window.click("swap", cx));
    session.run(cx, |window, _| {
        assert!(window.find("translating").visible())
    });
    cx.run_until_parked();
    session.run(cx, |window, _| {
        assert_eq!(text(window, "direction"), "EN → DE");
        assert_eq!(text(window, "output"), format!("{GERMAN} in de"));
    });
    let en_de = Direction::new(Language::english(), Language::german());
    assert_eq!(session.directions(), [None, Some(en_de)]);
}

#[gpui_kit::test]
async fn swap_uses_the_text_of_the_shown_result(cx: &mut TestAppContext) {
    let session = Session::start(cx).await;
    session.translate(cx, GERMAN);
    session.run(cx, |window, cx| {
        window.input(" Noch mehr.", cx);
        assert_eq!(input(window), format!("{GERMAN} Noch mehr."));
        window.click("swap", cx);
    });
    cx.run_until_parked();
    let calls = session.translator.calls.lock().unwrap();
    assert_eq!(calls.last().unwrap().0, GERMAN);
}

#[gpui_kit::test]
async fn copy_puts_the_translation_on_the_clipboard(cx: &mut TestAppContext) {
    let session = Session::start(cx).await;
    session.translate(cx, GERMAN);
    session.run(cx, |window, cx| window.click("copy", cx));
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some(ENGLISH));
}

#[gpui_kit::test]
async fn errors_show_inline_and_keep_the_input(cx: &mut TestAppContext) {
    let session = Session::start(cx).await;
    session.translate(cx, "Kaputt");
    session.run(cx, |window, _| {
        assert_eq!(text(window, "error"), "The translator broke");
        assert_eq!(input(window), "Kaputt");
        assert!(window.try_find("swap").is_none());
        assert!(window.try_find("copy").is_none());
    });
}

#[gpui_kit::test]
async fn missing_language_packs_point_to_settings(cx: &mut TestAppContext) {
    let session = Session::start(cx).await;
    session.translate(cx, "Fehlt");
    session.run(cx, |window, _| {
        let error = text(window, "error");
        assert!(
            error.starts_with("The German and English languages aren't installed."),
            "{error}"
        );
        assert!(error.contains("Translation Languages"), "{error}");
    });
}

#[gpui_kit::test]
async fn blank_text_does_nothing(cx: &mut TestAppContext) {
    let session = Session::start(cx).await;
    session.translate(cx, "   ");
    session.run(cx, |window, _| {
        assert!(window.find("output-empty").visible())
    });
    assert!(session.directions().is_empty());
}

#[gpui_kit::test]
async fn enter_alone_adds_a_line(cx: &mut TestAppContext) {
    let session = Session::start(cx).await;
    session.run(cx, |window, cx| {
        window.input("Hund", cx);
        window.press("enter", cx);
        assert_eq!(input(window), "Hund\n");
    });
    cx.run_until_parked();
    assert!(session.directions().is_empty());
}

fn image(bytes: &[u8]) -> ClipboardItem {
    ClipboardItem::new_image(&Image::from_bytes(ImageFormat::Png, bytes.to_vec()))
}

#[gpui_kit::test]
async fn pasting_an_image_fills_the_input_and_shows_the_english(cx: &mut TestAppContext) {
    let session = Session::start(cx).await;
    session.paste(cx, image(GERMAN_IMAGE));
    session.run(cx, |window, _| {
        assert_eq!(input(window), GERMAN);
        assert_eq!(text(window, "output"), ENGLISH);
        assert_eq!(text(window, "direction"), "DE → EN");
    });
    assert_eq!(*session.ocr.calls.lock().unwrap(), [GERMAN_IMAGE]);
    let de_en = Direction::new(Language::german(), Language::english());
    assert_eq!(session.directions(), [Some(de_en)]);
}

#[gpui_kit::test]
async fn reading_an_image_shows_progress(cx: &mut TestAppContext) {
    let session = Session::start(cx).await;
    cx.write_to_clipboard(image(GERMAN_IMAGE));
    session.run(cx, |window, cx| {
        window.press("cmd-v", cx);
        assert_eq!(text(window, "reading"), "Reading text…");
    });
}

#[gpui_kit::test]
async fn an_image_with_no_text_says_so_and_keeps_the_input(cx: &mut TestAppContext) {
    let session = Session::start(cx).await;
    session.run(cx, |window, cx| window.input("Hund", cx));
    session.paste(cx, image(BLANK_IMAGE));
    session.run(cx, |window, _| {
        assert_eq!(text(window, "error"), "No text found in the image.");
        assert_eq!(input(window), "Hund");
    });
    assert!(session.directions().is_empty());
}

#[gpui_kit::test]
async fn unreadable_images_show_the_error(cx: &mut TestAppContext) {
    let session = Session::start(cx).await;
    session.paste(cx, image(b"junk"));
    session.run(cx, |window, _| {
        assert_eq!(text(window, "error"), "Not an image")
    });
}

#[gpui_kit::test]
async fn pasting_text_still_inserts_it(cx: &mut TestAppContext) {
    let session = Session::start(cx).await;
    session.run(cx, |window, cx| window.input("Der ", cx));
    session.paste(cx, ClipboardItem::new_string("Hund".into()));
    session.run(cx, |window, _| {
        assert_eq!(input(window), "Der Hund");
        assert!(window.find("output-empty").visible());
    });
    assert!(session.ocr.calls.lock().unwrap().is_empty());
    assert!(session.directions().is_empty());
}

#[gpui_kit::test]
async fn typing_while_an_image_is_read_is_refused(cx: &mut TestAppContext) {
    let session = Session::start(cx).await;
    cx.write_to_clipboard(image(GERMAN_IMAGE));
    session.run(cx, |window, cx| window.press("cmd-v", cx));
    session.run(cx, |window, cx| {
        window.input("Hund", cx);
        assert_eq!(input(window), "");
    });
    cx.run_until_parked();
    session.run(cx, |window, cx| {
        assert_eq!(input(window), GERMAN);
        window.input(" Noch.", cx);
        assert_eq!(input(window), format!("{GERMAN} Noch."));
    });
}
