use super::*;

/// An editor's first word waits for its content (`EditorSession::opening`), and what cannot be
/// read, such as a block locked for a missing key, is an answer too: the editor says that. What
/// is told of its own edits is none.
#[test]
fn an_editor_waits_for_its_content_until_it_arrives_or_is_said_not_to() {
    let host = EditorHost::default();
    assert!(!host.awaits_content(), "it reads no content");
    host.follow(None);
    assert!(host.awaits_content());
    host.receive_from_replica(
        None,
        ToEditor::Lacking {
            reset: true,
            lacking: Vec::new(),
            held: Vec::new(),
        },
    );
    assert!(host.awaits_content(), "its content is still on the way");
    host.receive_from_replica(None, ToEditor::Failed("it is locked".into()));
    assert!(!host.awaits_content());
}
