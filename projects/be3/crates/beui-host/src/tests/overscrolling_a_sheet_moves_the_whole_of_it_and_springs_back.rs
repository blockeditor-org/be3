use super::*;
use crate::reactive::*;

#[test]
fn overscrolling_a_sheet_moves_the_whole_of_it_and_springs_back() {
    let _root = crate::reactive::RootScope::new();
    let sheet = NodeRef::new();
    let closed = create_signal(0);
    let document = sheet_of_rows(styled::Detent::High, sheet, closed);
    let mut harness = Harness::sized(document, Vec2::new(400.0, 600.0));
    harness.settle();
    let sheet = sheet.get();
    let content = SHEET_ROWS as f32 * SHEET_ROW_HEIGHT;

    let grip = harness.find("sheet.handle");
    harness.touch(TouchPhase::Start, pos2(200.0, 580.0));
    for step in 1..=60 {
        harness.touch(TouchPhase::Move, pos2(200.0, 580.0 - step as f32 * 15.0));
    }
    let rows = harness.find("rows");
    let pulled = harness.rect(rows).top();
    let lifted = harness.rect(grip).top();
    let end = sheet_scrolled(&harness, sheet);
    assert_eq!(
        sheet_raised(&harness, sheet),
        540.0,
        "the sheet stays at its top stop"
    );
    assert!(
        end > content - 540.0,
        "the content scrolls to its end, at {end}"
    );

    harness.touch(TouchPhase::End, pos2(200.0, -320.0));
    harness.advance(Duration::from_millis(100));
    harness.frame(Vec::new());
    let springing = harness.rect(rows).top();
    harness.settle();
    let rested = harness.rect(rows).top();
    assert!(
        pulled < rested && pulled > rested - 300.0,
        "pulling past it moves the content a little further, to {pulled} from {rested}"
    );
    let risen = harness.rect(grip).top() - lifted;
    assert!(
        (risen - (rested - pulled)).abs() < 0.5,
        "and its grip as far, by {risen}"
    );
    assert!(
        springing > pulled && springing < rested,
        "let go, the content springs back"
    );
    assert_eq!(sheet_scrolled(&harness, sheet), end, "and rests at its end");
}
