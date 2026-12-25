use super::*;

const APPS: &str = "#desktop.apps at ";

/// The desktop's window shows the root on a new device once its own is lost (`drive lose-gpu`),
/// with the clock stopped and nothing else happening, and each display its bar again.
#[test]
fn a_desktop_whose_gpu_is_lost_goes_on_on_a_new_one_on_each_display() {
    let mut host = HostTest::start(Options {
        desktop: true,
        gpu: true,
        displays: Some("1100x720,800x600"),
        ..Options::default()
    });
    host.run(&["settle"]);
    // A panel of the root's own, which nothing keeps: gone only once the root started again.
    host.click("52,700");
    host.wait("#desktop.apps.panel");
    host.run(&["lose-gpu"]);
    host.gone("#desktop.apps.panel");
    host.wait("Pane \"Desktop\"");
    host.run(&["settle"]);
    assert_eq!(host.count(APPS), 2, "a bar on each display");
    host.close();
}
