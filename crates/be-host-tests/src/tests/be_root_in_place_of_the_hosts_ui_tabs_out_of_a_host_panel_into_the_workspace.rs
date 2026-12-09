use super::*;

#[test]
fn be_root_in_place_of_the_hosts_ui_tabs_out_of_a_host_panel_into_the_workspace() {
    // The Performance panel the root draws in a tab of the workspace's has the keyboard once its
    // row in the host's menu opened it. Tab walks its one stop, then on out of it into the
    // workspace's view, rather than wrapping within the panel's document, as Tab under be-host
    // walks from the host's own controls into an app's.
    let mut host = HostTest::start(Options::default());
    let button = host.place("#file-tree.host-menu");
    let button = format!(
        "{:.0},{:.0}",
        button.0 + button.2 / 2.0,
        button.1 + button.3 / 2.0
    );
    host.run(&["settle"]);
    host.run(&["click", &button]);
    host.run(&["settle"]);
    host.click("#host.menu.panel.Performance");
    host.gone("#host.menu.status");
    host.wait("Tab \"Performance\" selected");
    host.run(&["settle"]);
    host.key("Tab");
    host.wait("ScrollView focused at 122,142");
    host.key("Tab");
    host.run(&["settle"]);
    host.key("Tab");
    host.wait("Tab \"Files\" selected focused");
    host.close();
}
