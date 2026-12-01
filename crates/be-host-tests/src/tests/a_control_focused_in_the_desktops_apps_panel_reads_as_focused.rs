use super::*;

#[test]
fn a_control_focused_in_the_desktops_apps_panel_reads_as_focused() {
    let mut host = HostTest::start(Options {
        own_ui: true,
        desktop: true,
        ..Options::default()
    });
    host.click("#desktop.apps");
    host.wait("#desktop.apps.sessions.new");
    host.run(&["a11y", "#desktop.apps.sessions.new", "focus"]);
    host.wait("ListBoxOption \"New session\" focused #desktop.apps.sessions.new");
    host.close();
}
