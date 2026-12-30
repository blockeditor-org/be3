use super::*;
use be_sdk_beui::beui::{Pos2, Rect};

/// As the slide a presentation edits, which it places to work in for as long as it shows it.
#[test]
fn a_canvas_worked_in_where_it_is_placed_follows_its_first_frame() {
    let slide = frame(7, CanvasPoint::default(), CanvasPoint::new(960.0, 540.0));
    let mut editor = editor(&[slide.clone()]);
    let place = Rect::from_min_size(Pos2::new(40.0, 30.0), Vec2::new(960.0, 540.0));
    editor.place_in(place, FrameChrome::Drawn);
    editor.run();
    assert_eq!(editor.intrinsic_size(), Some(place.size()));

    let mut resized = slide;
    resized.transform.size = CanvasPoint::new(720.0, 540.0);
    apply(
        &mut editor,
        InfiniteCanvasOperation::Update {
            entities: vec![resized],
        },
    );
    editor.run();
    assert_eq!(editor.intrinsic_size(), Some(Vec2::new(720.0, 540.0)));
}
