use super::*;
use be_sdk::testing::{Host, open};

use crate::desktop::Desktop;
use be_sdk_api::TrayWatch;

#[test]
fn a_watch_is_offered_once_the_host_answers_it() {
    let host = Host::default();
    let editor = open(&host, Uuid::new_v4());
    install();
    let _root = RootScope::new();
    let offered = Desktop::of(*editor).tray().signal();
    Toolkit::of(*editor).begin_frame();
    assert!(
        offered.with_untracked(Option::is_none),
        "a host that never answered the watch does not offer it"
    );

    host.set_watched::<TrayWatch>(&Vec::new());
    Toolkit::of(*editor).begin_frame();
    assert!(
        offered.with_untracked(Option::is_some),
        "an empty value is still offered, unlike one never answered"
    );
}
