use super::*;

use be_type_example_counter::CounterContent;

/// Who else is at a block, and what they show there, is in no picture of it, which would be drawn
/// anew as they move and shown to others after they left: only the block's open editor is told.
#[test]
fn who_is_there_is_told_no_editor_that_draws_a_picture() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let (block, _) = saved_counter();
    let mut editor = Editor::open(block, CounterContent::CONTENT_TYPE);
    let mut drawing = Editor::open(block, CounterContent::CONTENT_TYPE);
    drawing.served.count_given(drawing.instance);
    let kind = Uuid::from_u128(0xc0);
    for editor in [&mut drawing, &mut editor] {
        editor.to_replica(block, CounterContent::CONTENT_TYPE, &FromEditor::Resend);
    }
    let value = Some(vec![1]);
    let shows = FromEditor::ShowPresence { kind, value };
    editor.to_replica(block, CounterContent::CONTENT_TYPE, &shows);

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a test runtime starts");
    let task = tokio::task::LocalSet::new();
    let other = task.block_on(&runtime, async {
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
        other.show(kind, Some(vec![2]));
        other.settle().await;
        other
    });
    let there = |sent: &[ToEditor]| {
        let shows = |frame: &ToEditor| match frame {
            ToEditor::Presence { peers, .. } => !peers.is_empty(),
            _ => false,
        };
        sent.iter().any(shows)
    };
    editor.from_replica_until(block, there);
    assert!(!there(&drawing.from_replica(block)));
    task.block_on(&runtime, other.close());
}
