use super::*;

use crate::transfer::SavedBlock;
use be_block_content::BlockMetadata;

/// Others are let in between its messages, and what they find of it is none or all: a device
/// that stops halfway has no chat cut short.
#[tokio::test(flavor = "multi_thread")]
async fn a_long_chat_is_imported_a_message_at_a_time_and_kept_whole() {
    const MESSAGES: usize = 50;
    let harness = Harness::start().await;
    let peer = harness.owner("owner@example.com").await;
    let written_in = Uuid::now_v7();
    let log = (0..MESSAGES as u64).map(|seq| crate::ExportedEntry {
        organization: Uuid::nil(),
        block: written_in,
        seq,
        id: Uuid::now_v7(),
        author: Uuid::now_v7(),
        arrival: 0,
        said: None,
        signature: Vec::new(),
        rest: be_wasm_schema::Unknown::default(),
    });
    let chat = SavedBlock {
        id: Uuid::now_v7(),
        block_type: be_type_workspace::WorkspaceContent::CONTENT_TYPE,
        parent: None,
        metadata: BlockMetadata::named("Chat"),
        references: Vec::new(),
        content: None,
        log: log.collect(),
    };
    let pauses = std::cell::Cell::new(0);
    let queued = peer
        .queue_import(
            &[(chat, BlockParent::Root)],
            |_, imported| panic!("the chat was not kept: {imported:?}"),
            async || {
                assert_eq!(peer.kept_refs().outbox().len(), 0, "a part of it is kept");
                pauses.set(pauses.get() + 1);
            },
        )
        .await;
    assert_eq!(queued.blocks().count(), 1);
    assert_eq!(peer.kept_refs().outbox().len(), 1 + MESSAGES);
    assert!(pauses.get() > MESSAGES, "others were let in after each");
}
