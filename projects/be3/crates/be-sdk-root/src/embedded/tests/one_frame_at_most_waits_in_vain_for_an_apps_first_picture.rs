use super::*;

/// An app that starts, or has yet to show a whole picture, holds up one frame at most, so a page
/// that slides in keeps its pace while its app does.
#[test]
fn one_frame_at_most_waits_in_vain_for_an_apps_first_picture() {
    assert!(awaited(false, false), "what opens in time is drawn once");
    assert!(!awaited(false, true), "one frame went out without it");
    assert!(awaited(true, true), "what it shows may change");
}
