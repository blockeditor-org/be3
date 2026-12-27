use super::*;

/// What a call changes, the account must be able to edit, on every host: the dispatcher judges it
/// by the access its store reads.
#[test]
fn a_viewers_calls_that_change_a_block_are_refused() {
    let [viewed, edited, unlisted] = [1, 2, 3].map(Uuid::from_u128);
    let mut store = Recorded::default();
    store.listed.extend([(viewed, false), (edited, true)]);
    let mut op = 0;
    let mut taken = |made: &dyn Fn(OpId) -> Call| {
        op += 1;
        call(&mut store, INSTANCE, made(op)).changed
    };
    let mut acts = |block: Uuid, command: BlockCommand| {
        taken(&|op| Call::Act {
            reply: reply(op),
            block: block.into_bytes(),
            command: command.clone(),
        })
    };
    let within = |block: Uuid| BlockLocation::Block(block.into_bytes());

    for command in [
        BlockCommand::Undo,
        BlockCommand::Redo,
        BlockCommand::Define {
            change: None,
            key: [4; 16],
            value: None,
        },
        BlockCommand::SetParent(BlockLocation::Root),
        BlockCommand::Version(VersionCommand::Fork),
    ] {
        assert!(!acts(viewed, command.clone()), "a viewer's {command:?}");
        assert!(acts(edited, command.clone()), "an editor's {command:?}");
    }
    assert!(!acts(edited, BlockCommand::SetParent(within(viewed))));
    let adopt = VersionCommand::Adopt {
        block_id: viewed.into_bytes(),
    };
    assert!(!acts(edited, BlockCommand::Version(adopt)));
    assert!(acts(viewed, BlockCommand::Share), "shows a dialog");

    let mut creates = |block: Uuid, parent: BlockLocation| {
        taken(&|op| Call::CreateBlock {
            reply: reply(op),
            block: block.into_bytes(),
            block_type: [5; 16],
            parent,
            defined: Vec::new(),
            content: None,
            owner_only: false,
        })
    };
    assert!(!creates(unlisted, within(viewed)));
    assert!(creates(unlisted, within(edited)));
    assert!(
        !creates(edited, BlockLocation::Root),
        "a block there already"
    );

    let mut writes = |block: Uuid, replace: bool| {
        taken(&|op| Call::WriteContent {
            reply: reply(op),
            block: block.into_bytes(),
            content_type: [5; 16],
            content: be_lib_parts::WrittenContent {
                bytes: Vec::new(),
                parts: Vec::new(),
                secrets: be_sdk_api::HoldsSecrets(false),
            },
            replace,
        })
    };
    assert!(!writes(viewed, false));
    assert!(!writes(viewed, true));
    assert!(!writes(unlisted, true));
    assert!(writes(unlisted, false), "a new block's first content");
    assert!(writes(edited, true));
}
