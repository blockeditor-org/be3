use super::*;

use be_block_graph::Access;
use be_type_example_counter::CounterContent;

const CURSOR: Uuid = Uuid::from_u128(0xc0);

/// What an editor last shows of its person while the account may not read the block reaches the
/// block's other devices as the access comes back, without the editor showing it again.
#[test]
fn presence_shown_while_a_block_might_not_be_read_is_told_once_it_may() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let (block, _) = saved_counter();
    let mut editor = Editor::open(block, CounterContent::CONTENT_TYPE);
    be_host_stack::set_access_seen(block, Access::KnowExists);
    editor.step();
    let shows = |value| FromEditor::ShowPresence {
        kind: CURSOR,
        value: Some(vec![value]),
    };
    for message in [FromEditor::Resend, shows(1), shows(2)] {
        editor.to_replica(block, CounterContent::CONTENT_TYPE, &message);
    }
    be_host_stack::set_access_seen(block, Access::Manage);
    editor.step();

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a test runtime starts");
    tokio::task::LocalSet::new().block_on(&runtime, async {
        let store = be_block_store::MemoryStore::new();
        let peer = be_block_client::Peer::connect(harness.outside_config(), store)
            .await
            .expect("another device signs in");
        let sources = be_type_bundle::sources();
        let mut other = be_tool_cli::replica::Session::<_, CounterContent>::open(
            peer.into(),
            block,
            sources,
            Vec::new(),
        )
        .await
        .expect("another device opens the counter");
        while other.presence().is_empty() {
            let woken = other.next().await;
            other.handle(woken).await.expect("it is still connected");
        }
        let shown: Vec<_> = other.presence().iter().map(|peer| &peer.value).collect();
        assert_eq!(shown, [&[2]]);
        other.close().await;
    });
}
