use beui::{pos2, vec2};

use super::*;

#[test]
fn a_viewport_destination_is_the_size_the_surface_shows_at() {
    let destination = Rectangle::new((10.0, 7.0).into(), (200.0, 100.0).into());
    let shown = Rect::from_min_size(pos2(10.0, 7.0), vec2(200.0, 100.0));
    let whole = Rectangle::from_size((100.0, 50.0).into());
    assert_eq!(
        geometry(destination, whole, (100.0, 50.0).into()),
        (shown, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))),
        "the whole buffer fills the destination the client asked for"
    );
    let part = Rectangle::new((50.0, 0.0).into(), (50.0, 25.0).into());
    assert_eq!(
        geometry(destination, part, (100.0, 50.0).into()),
        (shown, Rect::from_min_max(pos2(0.5, 0.0), pos2(1.0, 0.5))),
        "a source rectangle picks that part of the buffer"
    );
}
