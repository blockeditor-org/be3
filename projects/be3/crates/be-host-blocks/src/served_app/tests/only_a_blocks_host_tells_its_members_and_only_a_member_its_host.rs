use super::*;

use be_block_graph::Access;
use be_sdk_api::BlockCommand;
use be_sdk_api::blocks::MemberSaid;
use be_type_example_counter::CounterContent;

/// On a block's host channel its host component alone speaks to the members, and an editor
/// opened as a Join member alone to the host: any other editor would speak as them.
#[test]
fn only_a_blocks_host_tells_its_members_and_only_a_member_its_host() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let counter = CounterContent::CONTENT_TYPE;
    let ((own, _), (other, _)) = (saved_counter(), saved_counter());
    let tell_member = || {
        BlockCommand::TellMember(MemberSaid {
            member: 1,
            payload: b"hi".to_vec(),
        })
    };
    let tell_host = || BlockCommand::TellHost(b"hi".to_vec());
    let denied = |editor: &mut Editor, block: Uuid, command: BlockCommand| {
        editor.denied(|| blocks::act(block.into_bytes(), command))
    };

    let mut editor = Editor::open(own, counter);
    assert!(denied(&mut editor, own, tell_member()));
    assert!(denied(&mut editor, own, tell_host()));

    let block = EditorBlock {
        id: own,
        block_type: counter,
        view_block: None,
    };
    let mut host = Editor::open_as(&app(), InstanceRole::Host(Uuid::nil(), block));
    assert!(denied(&mut host, other, tell_member()));
    assert!(denied(&mut host, own, tell_host()));
    assert!(!denied(&mut host, own, tell_member()));

    be_host_stack::simulate_access(own, Some(Access::Join));
    let mut member = Editor::open(own, counter);
    assert!(denied(&mut member, own, tell_member()));
    assert!(denied(&mut member, other, tell_host()));
    assert!(!denied(&mut member, own, tell_host()));
    let empty = BlockCommand::TellHost(Vec::new());
    assert!(denied(&mut member, own, empty), "the platform's own");
    be_host_stack::simulate_access(own, None);
}
