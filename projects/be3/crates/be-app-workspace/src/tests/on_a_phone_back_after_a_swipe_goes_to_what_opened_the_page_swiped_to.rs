use std::time::Duration;

use be_sdk_beui::beui::TouchPhase;

use super::*;

/// Swipes the bar's title by `by` points and lets go. Whether back is taken is, from then until the
/// page rests, `takes_back`.
fn swipe(fixture: &mut Fixture, by: f32, takes_back: bool) {
    let title = fixture.test.rect_of("dock.switch").center();
    fixture.test.fingers(TouchPhase::Start, &[(1, title)]);
    for step in 1..=5 {
        let along = title + Vec2::new(by * step as f32 / 5.0, 0.0);
        fixture.test.advance(Duration::from_millis(16));
        fixture.test.fingers(TouchPhase::Move, &[(1, along)]);
    }
    let end = title + Vec2::new(by, 0.0);
    fixture.test.fingers(TouchPhase::End, &[(1, end)]);
    for frame in 0..60 {
        fixture.test.advance(Duration::from_millis(16));
        assert_eq!(
            fixture.test.handles_back(),
            takes_back,
            "swiped by {by}, frame {frame} after it was let go"
        );
    }
    fixture.settle();
    fixture.test.settle();
}

fn back(fixture: &mut Fixture) {
    fixture.test.back();
    fixture.settle();
    fixture.test.settle();
}

#[test]
fn on_a_phone_back_after_a_swipe_goes_to_what_opened_the_page_swiped_to() {
    let (mut fixture, first) = editor_sized(Some(Vec2::new(390.0, 800.0)));
    let second = Uuid::new_v4();
    show(&mut fixture, first, None);
    fixture.test.settle();
    follow(&mut fixture, first, second);
    fixture.test.settle();
    back(&mut fixture);
    assert_eq!(fixture.shown(), vec![first]);
    for _ in 0..2 {
        swipe(&mut fixture, -100.0, true);
        assert_eq!(fixture.shown(), vec![second]);
        swipe(&mut fixture, 100.0, true);
        assert_eq!(fixture.shown(), vec![first]);
    }
    swipe(&mut fixture, -100.0, true);
    back(&mut fixture);
    assert_eq!(fixture.shown(), vec![first], "it was opened from there");

    // Opened from the files once more and gone back from, the first is only switched to.
    fixture.test.click("dock.switch");
    fixture.test.settle();
    fixture.test.click("dock.switcher.tab.1");
    fixture.settle();
    fixture.test.settle();
    show(&mut fixture, first, None);
    fixture.test.settle();
    back(&mut fixture);
    assert!(fixture.shown().is_empty());
    fixture.test.click("dock.switch");
    fixture.test.settle();
    fixture.test.click("dock.switcher.tab.2");
    fixture.settle();
    fixture.test.settle();
    assert_eq!(fixture.shown(), vec![first]);
    assert!(!fixture.test.handles_back());
    swipe(&mut fixture, -100.0, true);
    swipe(&mut fixture, 100.0, false);
}
