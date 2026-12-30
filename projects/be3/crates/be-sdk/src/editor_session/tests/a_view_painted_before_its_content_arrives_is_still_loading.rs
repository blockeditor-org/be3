use super::*;
use be_sdk_type_guest::editor::ToEditor;

/// A view painted before its editor has its content is no picture of it: whoever shows it waits for
/// the next, with which the editor says what it has.
#[test]
fn a_view_painted_before_its_content_arrives_is_still_loading() {
    let host = Host::default();
    let mut session = plain(&host);
    host.follow(None);
    assert!(session.finish(ViewId::MAIN, Frame::default()).loading);

    host.receive_from_replica(None, ToEditor::Failed("it is locked".into()));
    assert!(!session.finish(ViewId::MAIN, Frame::default()).loading);
}
