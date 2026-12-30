use super::*;

/// Compare devices is the settings block in another editor: it lies over the list in its tab, and
/// Back shows the list again.
#[test]
fn a_settings_page_of_the_same_block_lies_over_the_list() {
    let mut host = HostTest::start(Options::default());
    open_settings(&mut host);
    host.click("#settings.devices");
    host.wait("#devices.same");
    host.gone("#settings.display");
    host.wait("Tab \"Compare devices\" selected");
    host.run(&["settle"]);
    host.snapshot("a_settings_page_of_the_same_block_lies_over_the_list");
    host.click("#dock.editors.back");
    host.wait("#settings.display");
    host.gone("#devices.same");
    host.close();
}
