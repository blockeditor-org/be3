use super::*;

/// Its host hears of it with the next commit, which the driver makes for an editor that owes a
/// report.
#[test]
fn a_dock_changed_outside_a_frame_is_owed_until_it_is_reported() {
    let host = EditorHost::default();
    let mut session = plain(&host);
    session.report_states(&mut commit());
    assert!(!session.owes_report());

    Surface::of(host.clone()).declare_dock(Some(empty_dock()));
    assert!(session.owes_report());
    assert_eq!(docks_said(&mut session), 1);
    assert!(!session.owes_report());
    assert_eq!(docks_said(&mut session), 0);
}
