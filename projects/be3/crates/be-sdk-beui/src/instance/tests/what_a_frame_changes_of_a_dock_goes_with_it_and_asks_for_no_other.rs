use super::*;
use be_sdk_api::{DockMessage, DockRequest, DockTabPath};

#[test]
fn what_a_frame_changes_of_a_dock_goes_with_it_and_asks_for_no_other() {
    let mut session = docked_session();
    for _ in 0..4 {
        show_docked(&mut session, &[(View::MAIN, 0)], false);
    }
    dock_messages(&mut session);

    let asked = DockRequest::Show(DockTabPath::own(1));
    Surface::of(session.host().clone()).request_dock(asked.clone());
    let frames = session.frame(&[ViewId::MAIN]);
    assert_eq!(frames[0].repaint_after, None);
    let sent = dock_messages(&mut session);
    assert!(
        matches!(&sent[..], [DockMessage::Request(sent)] if sent.request == asked),
        "the frame's commit carries what was asked: {sent:?}"
    );
}
