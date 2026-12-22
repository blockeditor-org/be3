use super::*;

struct Plain;

impl Instance for Plain {
    fn connect(&mut self, _block_id: Uuid) {}
}

/// An editor's first commit says what it says of itself though that is the default, as its host
/// may hold what an earlier opening of it said; the ones after only what changed. One that asks
/// for the full screen again before it said that the person ended the last says both, in order.
#[test]
fn an_editor_says_how_it_is_once_opened_then_only_what_changed() {
    let host = EditorHost::new(Waker::default());
    let mut session = EditorSession::adopt(EditorInstanceId(1), Box::new(Plain), host.clone());
    let said = |session: &mut EditorSession| {
        let mut commit = be_sdk_api::LayoutCommit {
            serial: 0,
            sizes: Vec::new(),
            reports: Vec::new(),
            windows: Vec::new(),
            children: Vec::new(),
            window_requests: Vec::new(),
            docks: Vec::new(),
            editors: Vec::new(),
            views: Vec::new(),
        };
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

    host.present(true);
    assert_eq!(said(&mut session), [(false, true)]);
    session.stop_presenting();
    assert_eq!(said(&mut session), [(false, false)]);

    host.present(true);
    assert_eq!(said(&mut session), [(false, true)]);
    session.stop_presenting();
    host.present(true);
    assert_eq!(said(&mut session), [(false, false), (false, true)]);
    assert_eq!(said(&mut session), []);
}
