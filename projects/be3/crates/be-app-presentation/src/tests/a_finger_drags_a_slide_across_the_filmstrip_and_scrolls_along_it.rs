use super::*;
use be_sdk_beui::beui::Vec2;
use be_sdk_beui::beui::input::TouchPhase;

const PHONE: Vec2 = Vec2::new(390.0, 844.0);
const DOWN: Vec2 = Vec2::new(0.0, 1.0);
const RIGHT: Vec2 = Vec2::new(1.0, 0.0);

/// Down the side of the window, and side by side below the slide on a phone.
#[test]
fn a_finger_drags_a_slide_across_the_filmstrip_and_scrolls_along_it() {
    for (size, along, across) in [(None, DOWN, RIGHT), (Some(PHONE), RIGHT, DOWN)] {
        let (mut test, _editor) = editor(12);
        if let Some(size) = size {
            test = test.with_size(size);
        }
        test.settle();
        let ids = slide_ids(&test);
        let [first, second, third] =
            [0, 1, 2].map(|slide: usize| format!("presentation.slide.{}", ids[slide]));

        let grab = test.rect_of(&second).center();
        test.fingers(TouchPhase::Start, &[(1, grab)]);
        test.fingers(TouchPhase::Move, &[(1, grab - along * 40.0)]);
        test.fingers(TouchPhase::End, &[(1, grab - along * 40.0)]);
        test.settle();
        assert_eq!(
            slide_ids(&test),
            ids,
            "along the strip a finger lifts nothing"
        );
        let scrolled = test.rect_of(&second).center() - grab;
        assert!(
            scrolled.dot(along) < -20.0,
            "it scrolls the strip, {scrolled:?}"
        );
        test.fingers(TouchPhase::Start, &[(1, grab - along * 40.0)]);
        test.fingers(TouchPhase::Move, &[(1, grab)]);
        test.fingers(TouchPhase::End, &[(1, grab)]);
        test.settle();

        let grab = test.rect_of(&first).center();
        let onto = test.rect_of(&third).center() + along * 10.0;
        test.fingers(TouchPhase::Start, &[(1, grab)]);
        test.fingers(TouchPhase::Move, &[(1, grab + across * 30.0)]);
        test.fingers(TouchPhase::Move, &[(1, onto)]);
        test.fingers(TouchPhase::End, &[(1, onto)]);
        test.settle();
        assert_eq!(
            slide_ids(&test)[..3],
            [ids[1], ids[2], ids[0]],
            "across it the finger lifts the slide, which then goes where the finger does"
        );
    }
}
