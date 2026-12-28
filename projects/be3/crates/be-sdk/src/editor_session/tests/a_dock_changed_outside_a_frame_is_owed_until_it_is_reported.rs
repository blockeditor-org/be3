use super::*;

/// Its host hears of it with the next commit, which the driver makes for an editor that owes a
/// report.
#[test]
fn a_dock_changed_outside_a_frame_is_owed_until_it_is_reported() {
    let host = EditorHost::new(Waker::default());
    let mut session = EditorSession::adopt(EditorInstanceId(1), Box::new(Plain), host.clone());
    session.report_states(&mut commit());
    assert!(!session.owes_report());

    host.declare_dock(Some(empty_dock()));
    assert!(session.owes_report());
    assert_eq!(docks_said(&mut session), 1);
    assert!(!session.owes_report());
    assert_eq!(docks_said(&mut session), 0);
}
