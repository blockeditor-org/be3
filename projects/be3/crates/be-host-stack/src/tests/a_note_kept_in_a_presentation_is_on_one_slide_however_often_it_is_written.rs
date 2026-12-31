use super::*;

use be_block_repository::{CheckoutContent, MAIN_BRANCH, RepositoryContent, Written};
use be_sdk_api::VersionCommand;
use be_type_presentation::PresentationContent;

/// What was typed as a move took a note away is kept on a slide of its own. Another device that
/// writes the same move once more adds no second one, though a presentation may show a block twice.
#[test]
fn a_note_kept_in_a_presentation_is_on_one_slide_however_often_it_is_written() {
    let harness = Harness::start();
    harness.connect();
    let (deck, repository, note) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    wait_until("loaded the graph", |shared| {
        shared.graph.ready(crate::graph::Query::Roots)
            && is_known(PresentationContent::CONTENT_TYPE)
    });
    create(
        deck,
        PresentationContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::named("Deck"),
        Some(PresentationContent::default().written()),
        false,
    );
    make(repository, RepositoryContent::CONTENT_TYPE);
    use crate::graph::Query;
    ask_for(vec![
        Query::Roots,
        Query::Parents(deck),
        Query::Subtree(deck),
    ]);
    flush_and_send();
    show_version(repository, RepositoryContent::CONTENT_TYPE);
    version(repository, VersionCommand::Adopt { block_id: deck });
    wait_until("versioned the deck", |shared| {
        settled(shared, repository)
            && version_status(shared, repository).is_some_and(|status| !status.branches.is_empty())
    });
    let checkout = node(deck).and_then(|node| node.parent?.block());
    let checkout = checkout.expect("the deck moved into its checkout");
    show_version(checkout, CheckoutContent::CONTENT_TYPE);
    hold(deck, PresentationContent::CONTENT_TYPE);
    let on = |branch: &str| {
        wait_until(&format!("shows {branch}"), |shared| {
            settled(shared, checkout)
                && checkout_state(shared, checkout).is_some_and(|state| state.branch == branch)
        });
    };
    let name = "draft".to_owned();
    version(checkout, VersionCommand::CreateBranch { name });
    on("draft");
    create(
        note,
        be_type_text::TextContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Block(deck),
        be_block_content::BlockMetadata::named("Note"),
        Some(be_type_text::TextBlock::of("one\n").written()),
        false,
    );
    assert!(made(change_child(
        deck,
        PresentationContent::CONTENT_TYPE,
        be_block_content::ChildChange::Add(note)
    )));
    hold(note, be_type_text::TextContent::CONTENT_TYPE);
    flush_and_send();
    let slides = |shared: &Shared| {
        let held = shared.blocks.get(&deck)?;
        let deck = PresentationContent::decode(held.bytes()).ok()?.root();
        let shown = deck.slides.iter();
        let shown = shown.filter(|slide| slide.block.map(Uuid::from) == Some(note));
        Some(shown.count())
    };

    wait_until("has the slide", |shared| slides(shared) == Some(1));
    let (reached, held) = tokio::sync::oneshot::channel();
    let (go, gone) = tokio::sync::oneshot::channel();
    crate::hold_next_version_write((reached, gone));
    let branch = MAIN_BRANCH.to_owned();
    version(checkout, VersionCommand::Switch { branch });
    held.blocking_recv().expect("the move writes the deck");
    type_text(note, 3, " two");
    go.send(()).expect("the write waits");
    on(MAIN_BRANCH);
    flush_and_send();
    wait_until("kept the note", |shared| slides(shared) == Some(1));

    let turn = Uuid::now_v7();
    runtime().block_on(async {
        let peer = harness.outside_peer().await;
        let head = peer.remote_head(checkout).await.expect("the head is read");
        let content = peer.open::<CheckoutContent>(checkout).await;
        let mut state = content.expect("it opens").expect("it has content").root();
        let over = state.change("draft").expect("the draft has a change");
        state.written = Written {
            turn,
            over: vec![over],
        };
        let content = CheckoutContent::new(&state);
        let saved = peer.save(checkout, &content, head).await;
        let saved = saved.expect("the checkout is saved");
        saved.published().expect("nothing else moved it");
    });
    wait_until("wrote it once more", |shared| {
        settled(shared, checkout)
            && checkout_state(shared, checkout)
                .is_some_and(|state| state.written.turn == turn && !state.unwritten())
    });
    flush_and_send();
    assert_eq!(with_shared(slides).flatten(), Some(1));
}
