use super::*;

/// The demo's pages lie over one another in the workspace's dock, which draws their row and their
/// Back, and takes the key while the demo's view has the keyboard.
#[test]
fn a_folder_an_apps_dock_opens_over_another_goes_back_by_the_key_and_its_row() {
    let mut host = HostTest::start(Options::default());
    open_beui_demo(&mut host);
    host.click("#demo.catalog.Dock pages");
    host.click("#pages.folder.1");
    host.wait("Button \"Back to Home\"");
    host.click("#pages.folder.3");
    host.wait("Button \"Back to Plans\"");

    host.key("alt+Left");
    host.wait("Button \"Back to Home\"");
    host.wait("#pages.folder.3");
    host.click("Button \"Back to Home\"");
    host.wait("#pages.folder.1");
    host.gone("Button \"Back to Home\"");
    host.close();
}
