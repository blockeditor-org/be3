use super::*;
use crate::reactive::*;

#[test]
fn a_pull_on_a_short_list_in_a_sheet_moves_the_sheet() {
    let _root = crate::reactive::RootScope::new();
    let sheet = NodeRef::new();
    let closed = create_signal(0);
    let rows = create_signal(2);
    let document = sheet_around_a_list(styled::Detent::High, sheet, closed, rows);
    let mut harness = Harness::sized(document, Vec2::new(400.0, 600.0));
    harness.settle();
    let (search, list) = (harness.find("search"), harness.find("list"));
    let apart = |harness: &Harness| harness.rect(list).top() - harness.rect(search).top();
    let (rested, between) = (harness.rect(list), apart(&harness));

    let from = pos2(200.0, rested.top() + 30.0);
    harness.touch(TouchPhase::Start, from);
    harness.touch(TouchPhase::Move, from + Vec2::new(0.0, 40.0));
    harness.touch(TouchPhase::Move, from + Vec2::new(0.0, 80.0));
    assert!(harness.rect(list).top() > rested.top() + 30.0);
    assert_eq!(apart(&harness), between, "the list goes with its sheet");
}
