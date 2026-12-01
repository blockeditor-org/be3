use super::*;

#[test]
fn be_root_in_place_of_the_hosts_ui_shows_a_joined_dock() {
    // A beui demo block opened in a workspace tab: the workspace the root shows places the demo in
    // that tab's body. The root asks the demo's editor for its frame docked, the demo's dock joins
    // the workspace's in place of the tab (its Components and Docking tabs in the workspace's tab
    // bar), and the root shows the bodies the workspace places for them as the demo's own views.
    let mut host = HostTest::start(Options::default());
    open_beui_demo(&mut host);
    host.run(&["settle"]);
    host.snapshot("be_root_shows_a_joined_dock");
    host.close();
}
