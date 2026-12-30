use super::*;

/// A second view of a block opened while the lane holds it waits for the lane, and holds up nothing
/// typed in the first.
#[test]
fn what_is_typed_in_one_view_waits_for_no_other_view() {
    let block = Uuid::from_u128(1);
    let mut served = Served::default();
    served.in_lane.set(1);
    served.holding.borrow_mut().insert(block, 1);
    let attach = |editor| Command::Attach {
        block,
        content_type: Uuid::nil(),
        editor,
        editable: true,
    };
    let typed = |editor| Command::FromEditor {
        block,
        editor,
        app: String::new(),
        bytes: Vec::new(),
        at: std::time::Instant::now(),
    };
    assert!(served.defer(attach(2)).is_none());
    assert!(served.defer(typed(1)).is_some(), "the first view types on");
    assert!(served.defer(typed(2)).is_none(), "its view is yet to open");
    assert!(served.defer(typed(1)).is_some(), "whatever the other types");

    served.holding.borrow_mut().clear();
    assert_eq!(served.runnable().len(), 2);
}
