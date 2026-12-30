use super::*;

use be_block_content::LiveEdit;
use be_type_example_counter::{Counter, CounterContent};

/// An editor watching its block's members hears one go whose access is revoked right after a
/// publish, both landing before it looks again.
#[test]
fn an_editor_hears_a_member_go_when_their_access_is_revoked_with_a_publish() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let me = be_host_stack::account().expect("signed in");
    let (block, _) = saved_counter();
    pollster::block_on(be_host_stack::calls::create_agent(
        "Helper".to_owned(),
        None,
    ))
    .expect("the agent is made");
    let agent = be_host_stack::wait_until("the agent is a contact", |shared| {
        shared
            .contacts
            .iter()
            .find(|contact| contact.display_name == "Helper" && contact.record.is_some())
            .map(|contact| contact.account)
    });
    let made = be_host_stack::wait_until("the block is made", |shared| {
        shared.graph.get(block).map(|node| node.changed)
    });
    drop(be_host_stack::calls::set_access(
        block,
        agent,
        be_block_graph::Access::Edit,
    ));
    be_host_stack::wait_until("the mirror heard the grant", |shared| {
        shared
            .graph
            .get(block)
            .is_some_and(|node| node.changed > made)
            .then_some(())
    });

    let mut editor = Editor::open(block, CounterContent::CONTENT_TYPE);
    let told = editor.watch(BlockSubject::Members);
    let mut both = vec![me, agent];
    both.sort();
    assert_eq!(
        accounts(
            editor
                .next_members(&told)
                .expect("the server named the members")
        ),
        both
    );

    // A publish and then a revoke, which reseals the open block under a new key, all landing
    // before the editor's next frame: the block's head moves with its change every time the
    // editor looks, and the members are asked for again all the same.
    let (granted, head) = be_host_stack::node(block)
        .map(|node| (node.changed, node.head))
        .expect("the block is in the mirror");
    be_host_stack::operate(block, CounterContent::encode_operation(&Counter::add(1)));
    be_host_stack::flush_and_send();
    // The mirror takes the new head as it publishes, and the change once the server tells it.
    let published = be_host_stack::wait_until("the mirror heard the publish", |shared| {
        shared
            .graph
            .get(block)
            .filter(|node| node.head.is_some() && node.head != head && node.changed > granted)
            .map(|node| node.changed)
    });
    drop(be_host_stack::calls::set_access(
        block,
        agent,
        be_block_graph::Access::None,
    ));
    let revoked = be_host_stack::wait_until("the mirror heard the revoke", |shared| {
        shared
            .graph
            .get(block)
            .filter(|node| node.changed > published)
            .map(|node| node.changed)
    });
    // The block is resealed under its new key once the revoke ends.
    let resealed = be_host_stack::wait_until("the mirror heard the reseal", |shared| {
        shared
            .graph
            .get(block)
            .filter(|node| node.changed > revoked)
            .map(|node| node.changed)
    });
    let taken = || be_host_stack::node(block).is_some_and(|node| node.changed >= resealed);
    while !taken() {
        be_host_stack::take_updates_or_wait("the reseal", taken);
    }

    assert_eq!(
        accounts(
            editor
                .next_members(&told)
                .expect("the server named the members")
        ),
        [me]
    );
}
