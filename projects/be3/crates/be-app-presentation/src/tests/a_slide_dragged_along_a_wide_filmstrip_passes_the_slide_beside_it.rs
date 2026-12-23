use super::*;
use be_sdk_beui::beui::{PointerButton, Vec2};
use std::time::Duration;

const PHONE: Vec2 = Vec2::new(390.0, 844.0);

#[test]
fn a_slide_dragged_along_a_wide_filmstrip_passes_the_slide_beside_it() {
    let (test, _editor) = editor(3);
    let mut test = test.with_size(PHONE);
    test.settle();
    let ids = slide_ids(&test);

    let strip = test.rect_of("presentation.filmstrip");
    let first = test.rect_of(&format!("presentation.slide.{}", ids[0]));
    let second = test.rect_of(&format!("presentation.slide.{}", ids[1]));
    assert!(
        strip.width() > strip.height() && second.left() > first.right(),
        "below the slide the filmstrip lays its slides out side by side, {strip:?} {first:?} {second:?}"
    );

    let grab = test.point_of(&format!("presentation.slide.{}", ids[1]));
    let past = first.center() - Vec2::new(30.0, 0.0);
    let picture = format!("presentation.slide.{}.picture", ids[0]);
    let rested = test.rect_of(&picture);
    test.down(grab, PointerButton::Primary);
    test.hover(grab - Vec2::new(6.0, 0.0));
    test.hover(past);
    for _ in 0..10 {
        test.advance(Duration::from_millis(50));
        test.run();
    }
    let parted = test.rect_of(&picture);
    assert!(
        parted.left() > rested.left() + 1.0,
        "the slide it passes moves aside along the strip, {rested:?} -> {parted:?}"
    );
    test.snapshot("a_slide_dragged_along_a_wide_filmstrip_passes_the_slide_beside_it");

    test.up(past, PointerButton::Primary);
    test.settle();
    assert_eq!(slide_ids(&test), [ids[1], ids[0], ids[2]]);
}
