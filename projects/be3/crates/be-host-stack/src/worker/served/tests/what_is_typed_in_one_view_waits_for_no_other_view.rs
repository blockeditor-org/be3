use super::*;

/// A second view of a block opened while the lane holds it waits for the lane, and holds up nothing
/// typed in the first. An undo waits for the change of a child sent before it, which it would take
/// back an older one for, and what is typed goes past both but for an undo of its block.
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

    served.versions.set(1);
    let moved = Command::ChangeChild {
        block,
        content_type: Uuid::nil(),
        change: be_sdk_type_api::Change::Child(be_block_content::ChildChange::Add(block)),
        reply: Reply::new(drop),
    };
    let undo = Command::History {
        block,
        redo: false,
        reply: Reply::new(drop),
    };
    assert!(served.defer(moved).is_none());
    assert!(served.defer(typed(1)).is_some(), "typing goes past a move");
    assert!(served.defer(undo).is_none(), "it takes back the move");
    assert!(
        served.defer(typed(1)).is_none(),
        "it is typed after the undo"
    );
    served.versions.set(0);
    let order: Vec<&'static str> = served.runnable().iter().map(Command::name).collect();
    assert_eq!(order, ["change child", "history", "from editor"]);
}
