use super::*;

/// What waits for the lane holds up no edit elsewhere, though it may reach any block, nor one of
/// its own block, unless the editor needs it first.
#[test]
fn an_edit_waits_only_behind_what_its_editor_needs() {
    let [folder, note, new] = [1, 2, 3].map(Uuid::from_u128);
    let mut served = Served::default();
    served.in_lane.set(1);
    served.versions.set(1);
    served.holding.borrow_mut().insert(folder, 1);
    let operate = |block| Command::Operate {
        block,
        operation: Vec::new(),
        at: std::time::Instant::now(),
    };
    let version = Command::Version {
        block: note,
        command: be_sdk_api::VersionCommand::Fork,
    };
    let add = Command::ChangeChild {
        block: folder,
        content_type: Uuid::nil(),
        change: be_sdk_type_api::Change::Child(be_block_content::ChildChange::Add(new)),
        reply: Reply::new(drop),
    };
    let make = Command::Create {
        block: new,
        content_type: Uuid::nil(),
        parent: BlockParent::Block(folder),
        metadata: Default::default(),
        content: None,
        owner_only: false,
    };
    for waiting in [version, add, make] {
        assert!(served.defer(waiting).is_none());
    }
    for block in [note, folder] {
        assert!(served.defer(operate(block)).is_some());
        let undo = Command::History {
            block,
            redo: false,
            reply: Reply::new(drop),
        };
        assert!(served.defer(undo).is_some());
    }
    assert!(served.defer(operate(new)).is_none(), "it is yet to be made");

    served.holding.borrow_mut().clear();
    served.versions.set(0);
    let order: Vec<&'static str> = served.runnable().iter().map(Command::name).collect();
    assert_eq!(
        order,
        ["change child", "create", "operate"],
        "the version still waits"
    );
}
