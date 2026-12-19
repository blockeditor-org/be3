use super::*;
use be_lib_ui_types::input::{SCROLL_LINE, SCROLL_PAGE};
use beui::ScrollDelta;

#[test]
fn platform_scrolls_arrive_in_points() {
    let mut intaken = Intaken::new();
    let seen = intaken.frame(
        2.0,
        [
            Input::Scroll(ScrollDelta::Pixels(vec2(0.0, 30.0))).into(),
            Input::Scroll(ScrollDelta::Lines(vec2(0.0, -1.0))).into(),
            Input::Scroll(ScrollDelta::Pages(vec2(1.0, 0.0))).into(),
            Input::Scroll(ScrollDelta::Lines(Vec2::ZERO)).into(),
        ],
    );
    assert_eq!(
        seen,
        [
            Event::Scroll {
                delta: vec2(0.0, 15.0),
                notches: None,
            },
            Event::Scroll {
                delta: vec2(0.0, -SCROLL_LINE),
                notches: Some(vec2(0.0, -1.0)),
            },
            Event::Scroll {
                delta: vec2(SCROLL_PAGE, 0.0),
                notches: None,
            },
        ]
    );
}
