use be_sdk_root_testing::SECOND_CURSOR;

use super::*;

/// The root built on be-sdk-root that embeds the triangle (projects/be3/crates/be-sdk-root-testing), staged as
/// an app.
const ROOT: &str = be_sdk_root_testing::ENTRY;

/// The root asks what each of its windows shows (be3:root's `frame-done.windows`): over its
/// second window, shown in the host's own as the platform opens none of its own, the host shows
/// the cursor the root asks of that window, and outside it the host window's own again.
#[test]
fn the_host_shows_the_cursor_the_root_asks_of_the_window_under_the_pointer() {
    let mut host = HostTest::root(ROOT, Options::default());
    host.run(&["settle"]);
    host.run(&["move", "#root+600,400"]);
    // The root opens its second window where the pointer is.
    host.key("F11");
    host.run(&["settle"]);
    host.run(&["move", "#root+630,420"]);
    host.run(&["settle"]);
    // drive's `state` names the cursor as beui does.
    let wanted = &format!("cursor {SECOND_CURSOR:?}");
    let over = host.run(&["state"]);
    assert!(
        over.contains(wanted),
        "over the root's second window the host shows the cursor it asks of it, {wanted}: {over}"
    );
    host.run(&["move", "#root+1000,60"]);
    host.run(&["settle"]);
    let outside = host.run(&["state"]);
    assert!(
        !outside.contains(wanted),
        "outside it, the host's own window's cursor again: {outside}"
    );
    host.close();
}
