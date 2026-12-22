use super::*;

use be_sdk_api::BlockQuery;
use be_type_example_counter::CounterContent;

/// What the editor was sent of its block since: each of its content's frames, and whether its
/// listing was told, sorted.
fn sent(
    editor: &mut Editor,
    block: Uuid,
    listing: &Rc<RefCell<Vec<BlockValue>>>,
) -> Vec<&'static str> {
    // In step with the server too: the block's creation reaching it changes what its watch
    // answers, which would otherwise come after.
    be_host_stack::wait_until("held the block, in step with the server", |shared| {
        (shared.blocks.contains_key(&block)
            && shared.busy(true).is_empty()
            && shared.unsynced().is_empty())
        .then_some(())
    });
    let mut sent: Vec<&'static str> = editor
        .from_replica(block)
        .into_iter()
        .map(|_| "content")
        .collect();
    // A watch is told the latest value, which may change more than once on the way.
    if !listing.take().is_empty() {
        sent.push("blocks");
    }
    sent.sort_unstable();
    sent
}

/// An app's editor is sent its block's content and the blocks it lists once, and nothing again
/// while nothing changes; the app restarted (let go of, and run again) starts with nothing, so
/// its editor is sent everything again.
#[test]
fn an_app_run_again_is_sent_its_content_and_blocks_again() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let block = Uuid::new_v4();
    be_host_stack::create(
        block,
        CounterContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::default(),
        None,
        false,
    );
    let run = || {
        let mut editor = Editor::open(block, CounterContent::CONTENT_TYPE);
        let listing = editor.watch(BlockSubject::Blocks(BlockQuery::Block(block.into_bytes())));
        editor.to_replica(block, CounterContent::CONTENT_TYPE, &FromEditor::Resend);
        editor.until("the content and the listing", |editor| {
            !listing.borrow().is_empty()
                && editor
                    .replicas
                    .get(&block)
                    .is_some_and(|(_, sent)| !sent.borrow().is_empty())
        });
        (editor, listing)
    };
    let (mut editor, listing) = run();
    assert_eq!(sent(&mut editor, block, &listing), ["blocks", "content"]);
    let again = sent(&mut editor, block, &listing);
    assert!(again.is_empty(), "nothing changed since: {again:?}");

    drop(editor);
    let (mut editor, listing) = run();
    assert_eq!(
        sent(&mut editor, block, &listing),
        ["blocks", "content"],
        "an app run again starts with nothing, so it is sent everything again"
    );
}
