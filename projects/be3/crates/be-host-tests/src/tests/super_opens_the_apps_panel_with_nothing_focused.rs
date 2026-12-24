use super::*;

#[test]
fn super_opens_the_apps_panel_with_nothing_focused() {
    let mut host = HostTest::start(Options {
        desktop: true,
        // The desktop starts programs, and its Apps panel opens on a key, once it is their
        // compositor.
        gpu: true,
        ..Options::default()
    });
    host.run(&["settle"]);
    host.key("Super");
    host.wait("#desktop.apps.panel");
    host.close();
}
