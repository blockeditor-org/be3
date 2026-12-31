use super::*;
use be_block_content::{SEARCH_INDEX, be_block_model::BlockRef};
use be_type_chat::ChatContent;
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::WorkspaceContent;

use crate::search::SearchAsk;

/// What this device indexes as it makes it lies past its index's watermark, so the next
/// connection's catch-up lists all of it again.
#[test]
fn a_catch_up_writes_no_block_its_index_holds_already() {
    let mut harness = Harness::start();
    harness.connect();
    let team = Uuid::new_v4();
    create(
        team,
        WorkspaceContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::named("Team"),
        None,
        false,
    );
    let index = crate::wait_until("named its index", |shared| {
        let BlockRef(index) = shared.graph.get(team)?.metadata.get(&SEARCH_INDEX)?;
        Some(index)
    });
    // The catch-up of this connection is over, so the next one's lists all that is made now.
    wait_until("caught its index up", |shared| {
        shared.search.settled_at.contains_key(&index)
    });
    for name in ["Quinces", "Medlars", "Damsons"] {
        create(
            Uuid::new_v4(),
            TextContent::CONTENT_TYPE,
            be_block_graph::BlockParent::Block(team),
            be_block_content::BlockMetadata::named(name),
            Some(TextBlock::of("in the cellar").written()),
            false,
        );
    }
    // One this device can read only the name of, and one whose text is its log's.
    with_shared_mut(|shared| shared.search.no_module.insert(CounterContent::CONTENT_TYPE));
    create(
        Uuid::new_v4(),
        CounterContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Block(team),
        be_block_content::BlockMetadata::named("Jars"),
        Some(CounterContent::default().written()),
        false,
    );
    let chat = Uuid::new_v4();
    create(
        chat,
        ChatContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Block(team),
        be_block_content::BlockMetadata::named("Pickers"),
        Some(ChatContent::default().written()),
        false,
    );
    flush_and_send();
    let mut editor = Editor::<ChatContent>::attach_as(chat, "be3.chat");
    editor.wait("was sent the chat", |_| true);
    let (_, read) = editor.mirror.read_log(Some(0), 100);
    editor.send(read);
    let said = be_type_chat::ChatEntry::Message {
        time: be_block_commit::now_milliseconds(),
        body: "ladders at nine".to_owned(),
        reply_to: None,
        attachments: Vec::new(),
    };
    let along = be_block_content::Along::default();
    let (_, append) = editor.mirror.append(said.encode(), along);
    editor.send(append);
    let asked = SearchAsk {
        text: "ladders".to_owned(),
        within: None,
        types: Vec::new(),
        most: 50,
    };
    want_searches(Owner::Host, vec![asked.clone()]);
    let (written, settled) = crate::wait_until("indexed them", |shared| {
        let search = &shared.search;
        let found = search.answer(&asked)?;
        let all = found.complete && found.hits.len() == 1;
        (all && search.indexed() && shared.waiting == 0).then(|| {
            (
                search.blocks_written,
                search.settled_at.get(&index).copied(),
            )
        })
    });

    harness.stop_server();
    wait_until("noticed the server was gone", |shared| !shared.connected);
    harness.start_server();
    retry_now();
    crate::wait_until("caught up past them", |shared| {
        let now = shared.search.settled_at.get(&index).copied();
        (now > settled && shared.search.indexed()).then_some(())
    });

    let after = crate::wait_until("read the count", |shared| {
        Some(shared.search.blocks_written)
    });
    assert_eq!(after, written);
}
