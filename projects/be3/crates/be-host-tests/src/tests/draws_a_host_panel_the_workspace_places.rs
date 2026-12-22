use super::*;

#[test]
fn draws_a_host_panel_the_workspace_places() {
    // Under the root, the files' Account and settings button opens the
    // host's menu panel in a popover, which the root draws itself in the place the files give
    // it. Its Performance row asks the workspace to show that panel, as be-host's does: the
    // workspace places it as a tab, and the root draws the host's statistics there.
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
    host.snapshot("be_root_draws_the_hosts_menu_panel");
    // The popover grows to fit every row: Performance closes it as it asks for its panel,
    // which opens as a tab. What it shows of the host's statistics changes from run to run,
    // so only the tab and its title are painted.
    assert_eq!(
        asked_of_host(&host, "watch_statistics"),
        0,
        "no panel shows statistics"
    );
    host.click("#host.menu.panel.Performance");
    host.gone("#host.menu.status");
    host.wait("Tab \"Performance\" selected");
    host.run(&["settle"]);
    // The rows of what its host measures, under their headings.
    host.wait("Label value=\"Measurement\"");
    host.wait("Label value=\"Memory\"");
    let opened = asked_of_host(&host, "watch_statistics");
    assert!(opened > 0, "the open panel has the host keep them");
    host.crop("120,100,520,72");
    host.snapshot("be_root_draws_the_hosts_performance_panel");
    host.click("Button \"Close tab\"");
    host.gone("Tab \"Performance\"");
    host.run(&["settle"]);
    assert!(
        asked_of_host(&host, "watch_statistics") > opened,
        "the last panel closed, the host is told to stop"
    );
    host.close();
}
