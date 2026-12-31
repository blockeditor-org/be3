use super::*;
use crate::presence::CanvasCursor;
use be_sdk_beui::be_block_content::presence::PresenceKind;
use be_sdk_beui::beui::{Rect, Vec2};

/// The name over a frame is the canvas's own, so it is as large as the person has text, on the
/// screen, though what lies on the canvas keeps its size.
#[test]
fn a_frames_name_grows_with_the_persons_text_and_is_pressed_where_it_shows() {
    let mut editor = open(
        &vector([frame(
            2,
            CanvasPoint::new(0.0, 0.0),
            CanvasPoint::new(240.0, 160.0),
        )]),
        false,
        &[],
    );
    editor.presence_visible(true);
    let band = editor.content_rect().expect("the canvas reports its stage");
    editor.set_view(Rect::from_center_size(band.center(), band.size()), 1.0);
    editor.settle();
    let shown = |editor: &BeuiTest<CanvasRoot>| {
        editor.rect_of(&format!(
            "infinite-canvas.frame-name.{}",
            Uuid::from_u128(2)
        ))
    };
    let usual = shown(&editor);

    editor.body_text(24.0);
    editor.settle();
    let larger = shown(&editor);
    assert!(
        (larger.height() - usual.height() - 10.0).abs() < 0.5,
        "half as high again as 20: {usual:?} to {larger:?}"
    );
    assert_eq!(larger.bottom(), usual.bottom(), "the frame stays");

    editor.click(larger.min + Vec2::splat(4.0));
    editor.settle();
    let selection = editor
        .take_shown_presence()
        .iter()
        .rev()
        .find(|shown| shown.kind == CanvasCursor::ID)
        .and_then(|shown| CanvasCursor::decoded(shown.value.as_ref()?))
        .map(|cursor| cursor.selection);
    assert_eq!(selection, Some(vec![Uuid::from_u128(2)]));
    editor.snapshot("a_frames_name_grows_with_the_persons_text");
}
