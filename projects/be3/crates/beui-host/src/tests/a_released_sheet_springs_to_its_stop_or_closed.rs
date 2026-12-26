use super::*;
use crate::reactive::*;

#[test]
fn a_released_sheet_springs_to_its_stop_or_closed() {
    let _root = crate::reactive::RootScope::new();
    let sheet = NodeRef::new();
    let closed = create_signal(0);
    let document = sheet_of_rows(styled::Detent::Middle, sheet, closed);
    let mut harness = Harness::sized(document, Vec2::new(400.0, 600.0));
    harness.settle();
    let sheet = sheet.get();
    let height = |harness: &Harness| sheet_raised(harness, sheet);

    harness.finger_drag_and_hold(pos2(200.0, 450.0), pos2(200.0, 270.0));
    let let_go = height(&harness);
    harness.frame(Vec::new());
    let springing = height(&harness);
    assert!(
        springing > let_go && springing < 540.0,
        "released between stops, the sheet moves towards the nearest one \
         rather than jumping there, and is at {springing}"
    );
    harness.settle();
    assert_eq!(height(&harness), 540.0, "then comes to rest on it");

    let from = pos2(200.0, 200.0);
    harness.finger_drag(&[
        from,
        from + vec2(0.0, 40.0),
        from + vec2(0.0, 80.0),
        from + vec2(0.0, 120.0),
    ]);
    assert_eq!(
        closed.get_untracked(),
        0,
        "its owner hears of it once it is out of sight"
    );
    harness.settle();
    assert_eq!(
        closed.get_untracked(),
        1,
        "a quick flick down closes the sheet, though it was let go high up"
    );
    assert_eq!(
        height(&harness),
        300.0,
        "a sheet its owner keeps open rises again to where it rests"
    );
}
