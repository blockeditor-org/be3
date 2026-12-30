use super::*;

/// An editor's first commit says what it says of itself though that is the default, as its host
/// may hold what an earlier opening of it said; the ones after only what changed. One that asks
/// for the full screen again before it said that the person ended the last says both, in order.
#[test]
fn an_editor_says_how_it_is_once_opened_then_only_what_changed() {
    let host = Host::default();
    let mut session = plain(&host);
    let said = |session: &mut EditorSession| {
        let mut commit = commit();
        session.report_states(&mut commit);
        let reports = commit.editors.into_iter();
        reports
            .map(|report| (report.opened, report.state.presents))
            .collect::<Vec<_>>()
    };
    assert!(session.owes_report());
    assert_eq!(said(&mut session), [(true, false)]);
    assert!(!session.owes_report());
    assert_eq!(said(&mut session), []);

    session.editor().present(true);
    assert_eq!(said(&mut session), [(false, true)]);
    session.surface_event(SurfaceEvent::StopPresenting);
    assert_eq!(said(&mut session), [(false, false)]);

    session.editor().present(true);
    assert_eq!(said(&mut session), [(false, true)]);
    session.surface_event(SurfaceEvent::StopPresenting);
    session.editor().present(true);
    assert_eq!(said(&mut session), [(false, false), (false, true)]);
    assert_eq!(said(&mut session), []);
}
