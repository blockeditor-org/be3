use super::*;

use crate::desktop::Desktop;
use be_sdk_api::TrayWatch;

#[test]
fn a_watch_is_offered_once_the_host_answers_it() {
    let host = EditorHost::default();
    let editor = OwnedEditor::new(host.clone(), Uuid::new_v4());
    let _root = RootScope::new();
    let offered = Desktop::of(host.clone()).tray().signal();
    editor.begin_frame();
    assert!(
        offered.with_untracked(Option::is_none),
        "a host that never answered the watch does not offer it"
    );

    host.set_watched::<TrayWatch>(&Vec::new());
    editor.begin_frame();
    assert!(
        offered.with_untracked(Option::is_some),
        "an empty value is still offered, unlike one never answered"
    );
}
