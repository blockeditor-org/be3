use super::*;

/// Settings and a page opened from it in a tab of its own are documents two docks deep in a session
/// on the desktop, and declare no dock of their own: hidden, each stays open, so shown again it is whole
/// in the tab's first frame, which e-paper draws once.
#[test]
fn a_document_of_a_session_shown_again_is_drawn_once() {
    let mut host = HostTest::start(Options {
        desktop: true,
        gpu: true,
        ..Options::default()
    });
    host.click("#desktop.apps");
    host.click("#desktop.apps.sessions.new");
    host.wait("Pane \"Files\"");
    host.click("#file-tree.system.chevron");
    host.click("TreeItem \"Settings\"");
    host.wait("Heading \"This device\"");
    host.run(&["click", "#settings.display", "right"]);
    host.click("#settings.open-in-new-tab");
    host.wait("#display.theme");

    for (tab, held) in [
        ("Settings", "Heading \"This device\""),
        ("Display", "#display.theme"),
    ] {
        host.run(&["settle"]);
        host.run(&["step", "on"]);
        host.run(&["--no-settle", "click", &format!("Tab \"{tab}\"")]);
        let (_, _, first) = host.shot();
        let tree = host.tree();
        assert!(tree.contains(held), "{tab} opened again:\n{tree}");
        for frame in 1..10 {
            let (_, _, pixels) = host.shot();
            assert!(pixels == first, "{tab} was drawn again in frame {frame}");
        }
        host.run(&["step", "off"]);
    }
    host.close();
}
