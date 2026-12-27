use super::*;
use crate::HOST_EDITOR;
use be_sdk_type_guest::editor::ToEditor;

/// The host's own editor is attached to a block the host reads as it opens, before any other: a
/// snapshot sent to it would be made for nothing.
#[test]
fn a_block_the_host_reads_sends_its_own_editor_no_snapshot() {
    with_test_types(|peer, shared, mut replicas| async move {
        let block = block(&peer).await;
        peer.save(block, &base(), None)
            .await
            .expect("the block is written");
        replicas
            .open((&peer, &shared), block, Sections::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        replicas.attach(block, 1, true);
        let sent = |to: EditorId| {
            let held = shared.lock().unwrap();
            held.frames
                .iter()
                .filter(|(editor, _)| *editor == to)
                .filter(|(_, frame)| matches!(ToEditor::decode(frame), Some(ToEditor::Snapshot(_))))
                .count()
        };
        while sent(1) == 0 {
            replicas.woken().await;
            replicas.pump((&peer, &shared)).await;
        }
        assert_eq!(sent(HOST_EDITOR), 0);
    });
}
