use be_sdk_root_testing::SECOND_PRESSED;

use super::*;

/// The root built on be-sdk-root that embeds the triangle (projects/be3/crates/be-sdk-root-testing), staged as
/// an app.
const ROOT: &str = be_sdk_root_testing::ENTRY;

/// A window the root opens at the pointer shows there, as an overlay in the host's own window
/// where the platform opens no windows of its own; a press landing in it reaches the root as
/// that window's, by the root's id for it, in that window's points.
#[test]
fn a_press_in_a_root_window_reaches_the_root_under_its_id_in_its_points() {
    let mut host = HostTest::root(ROOT, Options::default());
    host.run(&["settle"]);
    host.run(&["move", "#root+600,400"]);
    // The root opens its second window where the pointer is.
    host.key("F11");
    host.run(&["settle"]);
    host.run(&["click", "#root+630,420"]);
    host.wait(&format!("{SECOND_PRESSED}30,20"));
    host.close();
}
