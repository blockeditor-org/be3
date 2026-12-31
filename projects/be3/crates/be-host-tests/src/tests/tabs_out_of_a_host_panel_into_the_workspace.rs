use super::*;

#[test]
fn tabs_out_of_a_host_panel_into_the_workspace() {
    // The Performance panel the root draws in a tab of the workspace's has the keyboard once its
    // row in the host's menu opened it. Tab walks its one stop, then on out of it into the
    // dock's tabs, over the workspace's view it fills, rather than wrapping within the panel's
    // document.
    let mut host = HostTest::start(Options::default());
    files_does(&mut host, "host-menu");
    host.run(&["settle"]);
    host.click("#host.menu.panel.Performance");
    host.gone("#host.menu.status");
    host.wait("Tab \"Performance\" selected");
    host.run(&["settle"]);
    host.key("Tab");
    host.wait("Button \"Copy performance report\" focused");
    host.key("Tab");
    host.wait("Tab \"My files\" selected focused");
    host.close();
}
