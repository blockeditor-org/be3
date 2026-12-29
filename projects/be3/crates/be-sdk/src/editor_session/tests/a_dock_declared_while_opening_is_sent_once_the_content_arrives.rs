use super::*;
use be_sdk_type_guest::editor::ToEditor;

/// What an editor says of itself waits for its content, or word that there is none to read, and its
/// dock with it.
#[test]
fn a_dock_declared_while_opening_is_sent_once_the_content_arrives() {
    let host = EditorHost::default();
    let mut session = plain(&host);
    host.follow(None);
    Surface::of(host.clone()).declare_dock(Some(empty_dock()));
    assert!(!session.owes_report());
    assert_eq!(docks_said(&mut session), 0);

    host.receive_from_replica(None, ToEditor::Failed("it is locked".into()));
    assert!(session.owes_report());
    assert_eq!(docks_said(&mut session), 1);
    assert!(!session.owes_report());
}
