use super::*;

use be_block_content::LiveEdit;
use be_type_example_counter::{Counter, CounterContent};

/// Waits until the editor's members are `accounts`, sorted.
fn members_are(editor: &mut Editor, told: &Rc<RefCell<Vec<BlockValue>>>, accounts: &[Uuid]) {
    while super::accounts(
        editor
            .next_members(told)
            .expect("the server named the members"),
    ) != accounts
    {}
}

/// When the publish follows the revoke.
#[derive(Clone, Copy, Debug)]
enum After {
    /// At once, the revoke still on its way.
    Sent,
    /// Once the mirror heard it, the reseal under the new key perhaps still under way.
    Heard,
    /// Once the mirror heard the open block resealed under the new key.
    Resealed,
}

/// A publish after a revoke lands on the open block wherever it falls in the revoke: at once,
/// once the mirror heard it, or once the block was resealed; its editor's members say the
/// grantee went each time.
#[test]
fn a_publish_after_a_revoke_lands_on_an_open_block() {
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
    let mut editor = Editor::open(block, CounterContent::CONTENT_TYPE);
    let told = editor.watch(BlockSubject::Members);
    members_are(&mut editor, &told, &[me]);
    let mut both = vec![me, agent];
    both.sort();

    for after in [After::Sent, After::Heard, After::Resealed] {
        drop(be_host_stack::calls::set_access(
            block,
            agent,
            be_block_graph::Access::Edit,
        ));
        members_are(&mut editor, &told, &both);
        let (granted, head) = be_host_stack::node(block)
            .map(|node| (node.changed, node.head))
            .expect("the block is in the mirror");

        // The revoke reseals the open block under a new key; a publish after it, wherever it
        // falls in that, lands with the flush that sends it.
        drop(be_host_stack::calls::set_access(
            block,
            agent,
            be_block_graph::Access::None,
        ));
        if let After::Heard | After::Resealed = after {
            let revoked = be_host_stack::wait_until("the mirror heard the revoke", |shared| {
                shared
                    .graph
                    .get(block)
                    .filter(|node| node.changed > granted)
                    .map(|node| node.changed)
            });
            if let After::Resealed = after {
                be_host_stack::wait_until("the mirror heard the reseal", |shared| {
                    shared
                        .graph
                        .get(block)
                        .is_some_and(|node| node.changed > revoked)
                        .then_some(())
                });
            }
        }
        be_host_stack::operate(block, CounterContent::encode_operation(&Counter::add(1)));
        be_host_stack::flush_and_send();
        be_host_stack::wait_until("the mirror heard the publish", |shared| {
            shared
                .graph
                .get(block)
                .is_some_and(|node| node.head.is_some() && node.head != head)
                .then_some(())
        });
        members_are(&mut editor, &told, &[me]);
    }
}
