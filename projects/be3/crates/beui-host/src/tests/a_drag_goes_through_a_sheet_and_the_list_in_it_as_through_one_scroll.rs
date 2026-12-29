use super::*;
use crate::reactive::*;

/// Up, a finger raises the sheet to its top and then scrolls the list; down, it scrolls the list to
/// its start and then lowers the sheet; and turning round on the way it goes through both as anew.
#[test]
fn a_drag_goes_through_a_sheet_and_the_list_in_it_as_through_one_scroll() {
    let _root = crate::reactive::RootScope::new();
    let sheet = NodeRef::new();
    let closed = create_signal(0);
    let rows = create_signal(SHEET_ROWS);
    let document = sheet_around_a_list(styled::Detent::Middle, sheet, closed, rows);
    let mut harness = Harness::sized(document, Vec2::new(400.0, 600.0));
    harness.settle();
    let sheet = sheet.get();
    let list = harness.find("list");
    let raised = |harness: &Harness| harness.document().scroll_offset(sheet);
    let scrolled = |harness: &Harness| harness.document().scroll_offset(list);
    let near = |at: f32, to: f32| (at - to).abs() < 1.0;
    let drag = |harness: &mut Harness, from: f32, to: f32| {
        let steps = ((to - from).abs() / 10.0) as usize;
        for step in 1..=steps {
            let y = from + (to - from) * step as f32 / steps as f32;
            harness.touch(TouchPhase::Move, pos2(200.0, y));
        }
    };
    assert_eq!(raised(&harness), 300.0, "it opens half open");

    harness.touch(TouchPhase::Start, pos2(200.0, 450.0));
    drag(&mut harness, 450.0, 350.0);
    let part = raised(&harness);
    assert!(
        part > 380.0 && scrolled(&harness) == 0.0,
        "raised to {part}"
    );
    drag(&mut harness, 350.0, 50.0);
    let top = raised(&harness);
    let far = scrolled(&harness);
    assert!(top > 500.0, "it is raised to its top, {top}");
    assert!(
        near(far, part + 300.0 - top),
        "and the list scrolls by what is left, {far}"
    );

    let beyond = 60.0;
    drag(&mut harness, 50.0, 50.0 + far);
    assert!(near(scrolled(&harness), 0.0) && near(raised(&harness), top));
    drag(&mut harness, 50.0 + far, 50.0 + far + beyond);
    assert_eq!(scrolled(&harness), 0.0, "past the list's start");
    assert!(
        near(raised(&harness), top - beyond),
        "the same drag lowers the sheet, to {}",
        raised(&harness)
    );

    drag(
        &mut harness,
        50.0 + far + beyond,
        50.0 + far + beyond - 100.0,
    );
    assert!(
        near(raised(&harness), top),
        "turned round, it raises it again"
    );
    assert!(
        near(scrolled(&harness), 40.0),
        "and then scrolls the list, to {}",
        scrolled(&harness)
    );
    harness.pause(Duration::from_millis(200));
    harness.touch(TouchPhase::End, pos2(200.0, far + beyond - 50.0));
    harness.settle();
    assert_eq!(raised(&harness), top, "let go, both stay");
    assert!(near(scrolled(&harness), 40.0));

    harness.finger_drag_and_hold(pos2(200.0, 200.0), pos2(200.0, 460.0));
    harness.settle();
    assert_eq!(
        raised(&harness),
        300.0,
        "let go lower, it settles on the nearest stop"
    );
    assert_eq!(closed.get_untracked(), 0);
}
