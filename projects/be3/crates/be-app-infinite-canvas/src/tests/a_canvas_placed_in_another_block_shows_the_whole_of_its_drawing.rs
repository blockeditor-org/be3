use super::*;
use be_sdk_beui::beui::{Pos2, Rect};

/// Placed by another editor, a canvas asks for the size of its drawing and shows it all there,
/// wherever on the canvas it is. While it is worked in, its place and its drawing stay where they
/// are, however far a new shape goes.
#[test]
fn a_canvas_placed_in_another_block_shows_the_whole_of_its_drawing() {
    let far = placed(1, CanvasShape::Rectangle, CanvasPoint::new(300.0, 200.0));
    let mut editor = editor(&[far.clone()]);
    let drawn = |editor: &BeuiTest<CanvasRoot>| {
        editor.rect_of(&format!("infinite-canvas.entity.{}", far.id))
    };
    let told = editor.intrinsic_size().expect("it tells its size");
    let place = Rect::from_min_size(Pos2::ZERO, told);
    editor.set_size(told);
    editor.place_in(place, FrameChrome::None);
    editor.run();
    assert_eq!(drawn(&editor).center(), place.center());

    let before = drawn(&editor);
    editor.place_in(place, FrameChrome::Drawn);
    editor.run();
    assert_eq!(drawn(&editor), before, "beneath the bars it has now");
    let farther = self::placed(2, CanvasShape::Rectangle, CanvasPoint::new(900.0, 700.0));
    apply(
        &mut editor,
        InfiniteCanvasOperation::Add {
            entity: Box::new(farther),
            pixels: None,
        },
    );
    editor.run();
    assert_eq!(editor.intrinsic_size(), Some(told));
    assert_eq!(drawn(&editor), before);

    editor.place_in(place, FrameChrome::None);
    editor.run();
    let told = editor.intrinsic_size().expect("it tells its size");
    assert!(told.x > 600.0 && told.y > 500.0, "{told:?}");
}
