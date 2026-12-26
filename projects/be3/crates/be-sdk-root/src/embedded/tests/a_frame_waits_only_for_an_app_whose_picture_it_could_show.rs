use super::*;

/// A frame of the root waits for an app that runs, for its first picture until one deadline, and
/// never for one that starts: a page that slides in keeps its pace while its app does.
#[test]
fn a_frame_waits_only_for_an_app_whose_picture_it_could_show() {
    for starting in [SessionState::Idle, SessionState::Starting] {
        assert!(!awaited(&starting, false, false), "{starting:?}");
    }
    let running = SessionState::Running;
    assert!(awaited(&running, false, false), "its first picture");
    assert!(!awaited(&running, false, true), "one frame went without it");
    assert!(awaited(&running, true, false), "what it shows may change");
}
