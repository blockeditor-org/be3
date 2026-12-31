use super::*;
use be_block_graph::{Access, BlockParent};
use be_type_text::{TextBlock, TextContent};

use crate::search::SearchAsk;

/// Waits until a search for `text` answers with `count` blocks, every queued edit indexed.
fn finds(text: &str, count: usize) {
    let ask = SearchAsk {
        text: text.to_owned(),
        within: None,
        types: Vec::new(),
        most: 50,
    };
    want_searches(Owner::Host, vec![ask.clone()]);
    crate::wait_until(&format!("found {text:?} {count} times"), |held| {
        let answer = held.search.answer(&ask)?;
        (answer.complete && answer.hits.len() == count).then_some(())
    });
}

/// A note made offline in a workspace this account may only view since is offered again among the
/// unsent edits once the workspace may be edited. Restored while the outbox has yet to drain, it is
/// back among the blocks at once, where a search finds it, and the server is sent it.
#[test]
fn a_note_restored_once_its_folder_may_be_edited_again_is_found_before_it_is_sent() {
    let harness = Harness::relayed();
    let shared = SharedWorkspace::new(&harness, true);
    let note = |text: &str| {
        let block = Uuid::new_v4();
        create(
            block,
            TextContent::CONTENT_TYPE,
            BlockParent::Block(shared.block),
            be_block_content::BlockMetadata::named("Note"),
            Some(TextBlock::of(text).written()),
            false,
        );
        block
    };
    note("quinces");
    finds("quinces", 1);
    // Still waiting as the account loses access, the first note or the index would be set aside too.
    flush_and_send();

    harness.relay().offline(true);
    wait_until("noticed it is offline", |held| !held.connected);
    let note = note("medlars");
    shared.grant(Access::View);
    harness.relay().offline(false);
    retry_now();
    shared.heard(Access::View);
    let offered = |offered: bool| {
        crate::wait_until("said whether the note may be sent again", move |held| {
            let unsent = held.unsent.iter().find(|unsent| unsent.block == note)?;
            (unsent.may_be_sent() == offered).then_some(())
        });
    };
    offered(false);
    shared.grant(Access::Edit);
    offered(true);

    crate::hold_drains(true);
    // The peer hears a little before the graph that the workspace may be edited again.
    crate::wait_until("shows that too", |held| {
        held.graph
            .get(shared.block)?
            .access
            .can_edit()
            .then_some(())
    });
    with_shared_mut(|held| {
        let mut node = held.graph.get(shared.block).expect("it shows").clone();
        node.access = Access::View;
        let changed = node.changed;
        held.graph.put(node, changed);
    });
    restore_unsent(note);
    finds("medlars", 1);
    assert_eq!(crate::unsent(), []);

    crate::hold_drains(false);
    crate::wait_until("sent the note", |held| {
        (held.waiting == 0 && held.unsent.is_empty()).then_some(())
    });
    shared
        .runtime
        .block_on(shared.peer.summary(note))
        .expect("the server has the note");
}
