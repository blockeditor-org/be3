use super::*;
use be_sdk_beui::beui::{TouchPhase, Vec2};
use be_type_pdf::PdfFile;
use std::time::Duration;

#[test]
fn a_page_a_finger_throws_runs_on_and_a_tap_stops_it() {
    let content = PdfFile::from_file("hello.pdf", document("20 20 160 50 re f"));
    let mut editor = editor(content).with_size(Vec2::new(390.0, 844.0));
    editor.settle_until("the page to be rendered", |editor| {
        editor.shown("pdf.error") || (editor.shown("pdf.tile.0") && !editor.wants_another_frame())
    });
    let place = |editor: &BeuiTest<PdfRoot>| editor.rect_of("pdf.tile.0").min;
    let from = editor.rect_of("pdf.tile.0").center();
    let throw = |editor: &mut BeuiTest<PdfRoot>| {
        let mut at = from;
        editor.fingers(TouchPhase::Start, &[(1, at)]);
        for _ in 0..6 {
            at += Vec2::new(12.0, 6.0);
            editor.advance(Duration::from_millis(16));
            editor.fingers(TouchPhase::Move, &[(1, at)]);
        }
        let held = place(editor);
        // The lift's own frames run it on already, as the page is rendered again meanwhile.
        editor.fingers(TouchPhase::End, &[(1, at)]);
        held
    };
    let held = throw(&mut editor);
    editor.settle();
    let whole = place(&editor) - held;
    assert!(whole.x > 10.0, "it runs on, by {whole:?}");

    let held = throw(&mut editor);
    editor.fingers(TouchPhase::Start, &[(1, from)]);
    let caught = place(&editor);
    editor.fingers(TouchPhase::End, &[(1, from)]);
    editor.settle();
    assert_eq!(place(&editor), caught, "a tap stops it");
    assert!((caught - held).x < whole.x, "on its way");
}
