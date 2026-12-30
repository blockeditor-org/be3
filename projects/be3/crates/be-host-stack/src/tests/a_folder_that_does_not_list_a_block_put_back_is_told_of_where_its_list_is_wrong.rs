use be_block_graph::BlockParent;

use super::*;
use crate::{ChildAnswer, Refusal, worker::Command};

/// A block put back where it was is to be listed there again. The person is told of a folder that
/// does not take that where its list is known to be wrong, or where nothing says what it did, but
/// not where its type refuses and nothing says that the list is wrong.
#[test]
fn a_folder_that_does_not_list_a_block_put_back_is_told_of_where_its_list_is_wrong() {
    let harness = Harness::start();
    harness.connect();
    let [attic, cellar, _, orchard] = four_folders();
    wait_until("lists the orchard", |held| {
        let lists = |folder| held.graph.get(folder)?.refers_to(orchard);
        lists(attic) == Some(true) && lists(cellar) == Some(false)
    });
    let (shared, handover) = with_stack(|stack| {
        let shared = std::sync::Arc::clone(&stack.shared);
        (shared, std::sync::Arc::clone(&stack.handover))
    })
    .expect("the stack runs");
    let peer = with_shared(|held| held.peer.clone())
        .flatten()
        .expect("the stack has a peer");
    // As the refused move left the attic's list.
    with_shared_mut(|held| held.graph.refer(attic, Vec::new()));
    let answered = |answer| {
        let to = BlockParent::Block(cellar);
        let commands = crate::worker::moved_back(&peer, &shared, orchard, to);
        let [Command::ChangeChild { block, reply, .. }] =
            <[Command; 1]>::try_from(commands).unwrap_or_else(|_| panic!("the attic's alone"))
        else {
            panic!("no change of a list");
        };
        assert_eq!(block, attic);
        // As the worker answers it, which is heard with its next update.
        tokio::task::LocalSet::new().block_on(&runtime(), async {
            let _worker = crate::seen::Worker::enter(&shared, &handover);
            reply.send(answer);
        });
    };
    let told = "“Orchard” could not be listed in “Attic” again, though it is there.";

    answered(ChildAnswer::Refused(Refusal::Type));
    assert_eq!(noticed("“Orchard”"), told);
    be_host_base::notices::clear();
    with_shared_mut(|held| held.graph.forget(attic));
    answered(ChildAnswer::Refused(Refusal::Type));
    flush();
    assert_eq!(notices_about(""), [""; 0], "its list may be right");
    answered(ChildAnswer::Lost);
    assert_eq!(noticed("“Orchard”"), told);
}
