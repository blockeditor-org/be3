use be_sdk_beui::be_block::{WORKSPACE_TYPE, my_files};
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{AccessLevel, BlockCommand, BlockInfo, ChildContent, PickPurpose, PickedBlock};
use be_sdk_test::HostCall;

use super::*;

const FOLDER: Uuid = Uuid::from_u128(0x6665_0001);

/// The one thing asked of the host's blocks since the last, and the change it goes by.
fn asked(fixture: &mut Fixture) -> Uuid {
    match fixture.test.take_block_commands()[..] {
        [(_, BlockCommand::Move { change, .. } | BlockCommand::Delete { change, .. })] => change,
        ref other => panic!("one block is moved or deleted, not {other:?}"),
    }
}

/// What was told is `said`, and its Undo takes back `change`.
fn undone(fixture: &mut Fixture, change: Uuid, said: &str) {
    let told = fixture.test.take_offers();
    let [told] = &told[..] else {
        panic!("one thing is told, not {told:?}");
    };
    assert_eq!(told.message, said);
    let offer = told.offer.as_ref().expect("Undo is beside it").id;
    fixture.test.take_up_offer(offer);
    let steps = fixture.test.take_requests_where(|call| match call {
        HostCall::StepChanges {
            changes, undone, ..
        } => Ok((changes, undone)),
        other => Err(other),
    });
    assert_eq!(steps, [(vec![change], true)]);
}

/// Each tells what it did with Undo beside it, as the files' menu does. A workspace stays at the
/// top, and My files would only come back.
#[test]
fn a_files_details_move_and_delete_it_but_never_move_a_workspace() {
    let (mut fixture, opened) = editor_sized(Some(Vec2::new(390.0, 800.0)));
    fixture.test.catalog(catalog());
    let mine = my_files(fixture.host.organization_id(), fixture.host.account_id());
    let team = Uuid::from_u128(0x6665_0002);
    let mut notes = BlockInfo::new(opened, SHOWN_TYPE, BlockParent::Unfiled);
    notes.set_name("Notes");
    let workspaces = [mine, team].map(|id| BlockInfo::new(id, WORKSPACE_TYPE, BlockParent::Root));
    for mut block in workspaces.into_iter().chain([notes]) {
        block.access = AccessLevel::Manage;
        fixture.test.store().add_block(block);
    }
    let details = |fixture: &mut Fixture, block: Uuid| {
        show(fixture, block, None);
        let child = child_of(fixture, block);
        fixture.test.child_details(child);
        fixture.settle();
        fixture.test.settle();
    };

    details(&mut fixture, opened);
    fixture.test.take_block_commands();
    fixture.test.click("workspace.details.move");
    fixture.settle();
    let picker = fixture.test.placed_picker().expect("Move asks where to");
    let ChildContent::Picker { filter, .. } = picker.content else {
        unreachable!("placed_picker finds only a picker");
    };
    let PickPurpose::Move(moved) = filter.purpose else {
        panic!("it asks for a place to move to");
    };
    assert_eq!(moved.len(), 1);
    assert_eq!(
        (moved[0].block_id, moved[0].from),
        (opened, BlockParent::Unfiled)
    );
    fixture.test.answer_picker(Ok(Some(PickedBlock {
        block_id: FOLDER,
        block_type: FolderContent::CONTENT_TYPE,
        linked: false,
        name: Some("Trips".to_owned()),
        placed: None,
        at: None,
    })));
    fixture.settle();
    let change = asked(&mut fixture);
    undone(&mut fixture, change, "\u{201c}Notes\u{201d} moved to Trips");

    details(&mut fixture, opened);
    fixture.test.click("workspace.details.delete");
    fixture.settle();
    let change = asked(&mut fixture);
    undone(
        &mut fixture,
        change,
        "\u{201c}Notes\u{201d} moved to Recently Deleted",
    );

    for (workspace, deletable) in [(team, true), (mine, false)] {
        details(&mut fixture, workspace);
        assert!(fixture.test.shown("workspace.details.rename"));
        assert!(!fixture.test.shown("workspace.details.move"));
        assert_eq!(fixture.test.shown("workspace.details.delete"), deletable);
        fixture.test.key(Key::Escape, Modifiers::NONE);
        fixture.settle();
        fixture.test.settle();
    }
}
