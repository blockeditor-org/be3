use be_block_content::BlockContent;
use be_type_example_counter::{Counter, CounterContent};

use super::*;

/// An editor stays attached while its replica ends and another opens in its place. What it does
/// meanwhile the ended replica never took and the next is given, which tells the editor that its
/// snapshot holds both that and what the first replica took before.
#[test]
fn an_edit_made_while_its_replica_reopens_is_shown_to_its_editor_once() {
    with_test_types(|peer, shared, mut replicas| async move {
        let block = peer
            .create::<CounterContent>(BlockParent::Root)
            .await
            .expect("the counter is made");
        replicas
            .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        let editor = 7;
        let mut mirror =
            attach_mirror::<CounterContent>(&peer, &shared, &mut replicas, block, editor).await;
        let add = |by, mirror: &mut be_sdk_type_guest::editor::EditorMirror<CounterContent>| {
            let message = mirror.operate(None, Counter::add(by));
            message.expect("the editor has content").encode()
        };

        let now = std::time::Instant::now;
        let first = add(1, &mut mirror);
        replicas.relay_from_editor(block, editor, first, now());
        let settled = tokio::time::timeout(std::time::Duration::from_secs(30), async {
            while mirror.pending() > 0 || replicas.joining() || replicas.ordering() {
                step(&peer, &shared, &mut replicas).await;
                receive_frames(&shared, &mut replicas, block, editor, &mut mirror);
            }
        });
        settled.await.expect("the first edit is in the order");

        let openings = replicas.openings.len();
        replicas.reopen(block);
        let second = add(10, &mut mirror);
        replicas.relay_from_editor(block, editor, second, now());
        assert_eq!(
            replicas.openings.len(),
            openings,
            "it was made before the next opened"
        );

        let opened = tokio::time::timeout(std::time::Duration::from_secs(30), async {
            while replicas.openings.len() == openings
                || replicas.joining()
                || replicas.ordering()
                || counted(&peer, &shared, &mut replicas, block).await != 11
            {
                step(&peer, &shared, &mut replicas).await;
            }
        });
        opened.await.expect("the next replica holds both edits");
        receive_frames(&shared, &mut replicas, block, editor, &mut mirror);
        let shown = mirror.content().expect("the editor has content");
        assert_eq!((shown.root().value(), mirror.pending()), (11, 0));
    });
}
