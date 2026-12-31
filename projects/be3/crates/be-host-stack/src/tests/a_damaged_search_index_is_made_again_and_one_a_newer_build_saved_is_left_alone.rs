use super::*;
use be_block_content::{BlockContent, ChildChange, SEARCH_INDEX, be_block_model::BlockRef};
use be_block_search_index::SearchIndexContent;
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::WorkspaceContent;
use be_wasm_schema::Schema;

use crate::search::{SearchAsk, Unwritten};

/// An index as a later build may write it: its fields, and one that must be understood.
#[derive(Default, Schema)]
#[schema(unfrozen)]
struct LaterIndex {
    watermark: u64,
    segments: Vec<u8>,
    retired: Vec<u8>,
    removed_blocks: Vec<u8>,
    table: Vec<u8>,
    #[schema(critical)]
    ranks: u32,
}

#[derive(Schema)]
#[schema(unfrozen)]
struct LaterHeader {
    index: LaterIndex,
}

#[test]
fn a_damaged_search_index_is_made_again_and_one_a_newer_build_saved_is_left_alone() {
    // Also when what this device wrote to it offline meets the damaged one.
    for writes_offline in [false, true] {
        damaged_then_newer(writes_offline);
    }
}

fn damaged_then_newer(writes_offline: bool) {
    let harness = Harness::relayed();
    harness.connect();
    let workspace = Uuid::new_v4();
    create(
        workspace,
        WorkspaceContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::named("Team"),
        None,
        false,
    );
    wait_until("knew the folder's type", |_| {
        is_known(WorkspaceContent::CONTENT_TYPE)
    });
    let write_note = || {
        let note = Uuid::new_v4();
        create(
            note,
            TextContent::CONTENT_TYPE,
            be_block_graph::BlockParent::Block(workspace),
            be_block_content::BlockMetadata::named("Note"),
            Some(TextBlock::of("apples and pears").written()),
            false,
        );
        assert!(made(change_child(
            workspace,
            WorkspaceContent::CONTENT_TYPE,
            ChildChange::Add(note)
        )));
        note
    };
    let mut notes = std::collections::BTreeSet::from([write_note()]);
    let ask = SearchAsk {
        text: "apples".to_owned(),
        within: None,
        types: Vec::new(),
        most: 50,
    };
    want_searches(Owner::Host, vec![ask.clone()]);
    let finds = |notes: &std::collections::BTreeSet<Uuid>| {
        crate::wait_until("found the note in a whole index", |shared| {
            let answer = shared.search.answer(&ask)?;
            let found = answer.hits.iter().map(|hit| hit.block_id).collect();
            (answer.complete && *notes == found).then_some(())
        })
    };
    finds(&notes);
    let index = crate::wait_until("named the workspace's search index", |shared| {
        let node = shared.graph.get(workspace)?;
        node.metadata
            .get(&SEARCH_INDEX)
            .map(|BlockRef(index)| index)
    });
    wait_until("sent what it indexed", |shared| {
        shared.connected && shared.waiting == 0
    });

    // While this device is away, a build with a fault writes what is no index.
    let other = Device::past_the_relay(&harness);
    let head = || {
        let peer = std::sync::Arc::clone(&other.peer.borrow());
        let asked = other.runtime.block_on(peer.remote_head(index));
        asked.expect("the server answers")
    };
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    if writes_offline {
        notes.insert(write_note());
        finds(&notes);
    }
    let mut cut = SearchIndexContent::default().encode();
    cut.pop();
    other.overwrite(index, be_block_graph::SEARCH_INDEX_TYPE, cut);
    let damaged = head();
    harness.relay().offline(false);
    retry_now();
    // The catch-up lists every block again, though none of them changed.
    wait_until("wrote the index again", |shared| {
        shared.connected && shared.waiting == 0 && head() != damaged
    });
    finds(&notes);

    let later = LaterIndex {
        ranks: 1,
        ..LaterIndex::default()
    };
    let later = be_wasm_schema::encode_head(&LaterHeader { index: later }, 0).unwrap();
    other.overwrite(index, be_block_graph::SEARCH_INDEX_TYPE, later);
    let newer = head();
    let peer = std::sync::Arc::clone(&other.peer.borrow());
    let written = other.runtime.block_on(crate::search::write(
        peer.as_ref(),
        index,
        be_lib_search::Batch::default(),
        0,
    ));
    assert!(matches!(written, Err(Unwritten::Failed(_))), "{written:?}");
    assert_eq!(peer.pending_commits(index), []);
    assert_eq!(head(), newer);
}
