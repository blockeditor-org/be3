use be_block_content::BlockContent;
use be_type_text::{TextBlock, TextContent};

use super::*;

/// A container whose manifest takes a replaced child can still refuse one at its type: a text
/// that no longer names the block unlinked. It is asked before the copy is made, so no copy is
/// left behind, and the person is told the text still links to the original.
#[test]
fn an_unlink_the_containers_type_refuses_makes_no_copy() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let (source, notes) = (Uuid::new_v4(), Uuid::new_v4());
    let text = TextContent::CONTENT_TYPE;
    make(
        source,
        text,
        BlockParent::Root,
        "Source",
        TextBlock::of("source").encode(),
    );
    make(
        notes,
        text,
        BlockParent::Root,
        "Unlinked notes",
        TextBlock::of("no link").encode(),
    );
    synced();
    let _apps = known(&[text]);
    let mut core = core();
    core.block_types.insert(source, text);
    core.block_types.insert(notes, text);

    core.transfer(|transfers, host| {
        transfers.queue(
            host,
            source,
            BlockCommand::Unlink {
                container: notes.into_bytes(),
            },
        )
    });
    core.transfer(|transfers, host| transfers.process_pending_copies(host));
    let copy = core
        .transfers
        .first_copy()
        .expect("the copy is made and sent to the text before its type answers");
    settle(&mut core);

    assert!(refused("Unlinked notes can't take its own copy"));
    assert!(
        be_host_stack::node(copy).is_none(),
        "no copy is made, so none is left in Recently Deleted"
    );
}
