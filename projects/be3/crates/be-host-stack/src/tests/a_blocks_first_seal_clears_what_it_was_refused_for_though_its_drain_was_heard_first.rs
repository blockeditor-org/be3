use be_block_type_host::Host;
use be_sdk_type_api::{Status, UndoState};

use super::*;

/// A new block's first seal the server takes may reach the graph from the outbox's drain before
/// its replica reports it. The report is still what saved the block: what it was refused for is
/// not shown any more, and the save counts.
#[test]
fn a_blocks_first_seal_clears_what_it_was_refused_for_though_its_drain_was_heard_first() {
    let block = Uuid::from_u128(1);
    let head = be_block_commit::CommitId::from_hash(be_lib_parts::Hash::of(b"sealed"));
    let shared = std::sync::Arc::new(std::sync::Mutex::new(Shared::default()));
    shared.lock().unwrap().graph.change(crate::graph::Node {
        id: block,
        content_type: CounterContent::CONTENT_TYPE,
        author: None,
        parent: Some(be_block_graph::BlockParent::Root),
        access: be_block_graph::Access::Edit,
        references: None,
        metadata: be_block_content::BlockMetadata::default(),
        head: None,
        locked: false,
        held: true,
        unplaced: None,
        sets_access: false,
        owner_only: false,
        size: 0,
        tree_size: 0,
        changed: 0,
        entry: None,
        unread: 0,
    });
    let reports = |head| {
        Shared::status(
            &shared,
            block,
            &Status {
                head,
                holder: true,
                undo: Some(UndoState {
                    can_undo: false,
                    can_redo: false,
                    restarted_at: None,
                    lost_edits: false,
                }),
                ..Status::default()
            },
        );
    };
    reports(None);
    {
        let mut held = shared.lock().unwrap();
        held.sync_error = Some("refused".to_owned());
        held.kept_back.insert(
            (block, crate::worker::Kept::NotTaken),
            crate::worker::KeptBack {
                head: None,
                told: "refused".to_owned(),
            },
        );
        held.graph.drained_head(block, head);
        assert_eq!(held.graph.get(block).and_then(|node| node.head), Some(head));
    }
    reports(Some(head));

    let held = shared.lock().unwrap();
    assert!(held.kept_back.is_empty() && held.sync_error.is_none());
    assert_eq!(held.saves, 1);
}
