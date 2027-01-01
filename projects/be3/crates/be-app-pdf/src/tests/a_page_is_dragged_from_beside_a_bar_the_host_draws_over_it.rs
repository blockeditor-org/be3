use super::*;
use be_sdk_beui::beui::{Sides, Vec2, pos2};
use be_type_pdf::PdfFile;

/// What the bars over the page leave clear of its edge shows the page, and answers there.
#[test]
fn a_page_is_dragged_from_beside_a_bar_the_host_draws_over_it() {
    let content = PdfFile::from_file("hello.pdf", document("20 20 160 50 re f"));
    let mut editor = editor(content)
        .with_size(Vec2::new(390.0, 844.0))
        .beneath(Sides::ZERO.left(80.0));
    editor.settle_until("the page to be rendered", |editor| {
        editor.shown("pdf.error") || (editor.shown("pdf.tile.0") && !editor.wants_another_frame())
    });
    let clear = editor.content_rect().expect("the page is laid out");
    assert_eq!(clear.left(), 80.0);
    let page = editor.rect_of("pdf.tile.0");
    let beside = pos2(30.0, clear.center().y);
    let by = Vec2::new(40.0, 30.0);
    editor.drag(beside, beside + by);
    let moved = editor.rect_of("pdf.tile.0").min - page.min;
    assert!(
        (moved - by).length() < 0.01,
        "the page goes with the pointer, by {moved:?}"
    );
}
