use super::*;

/// Compare devices is the settings block in another editor: the list opens it in its own tab,
/// after it, and stays there itself.
#[test]
fn a_settings_page_of_the_same_block_is_a_document_beside_the_list() {
    let mut host = HostTest::start(Options::default());
    open_settings(&mut host);
    host.click("#settings.devices");
    host.wait("#devices.same");
    host.gone("#settings.display");
    host.wait("Tab \"Compare devices +1\" selected");
    host.run(&["settle"]);
    host.snapshot("a_settings_page_of_the_same_block_is_a_document_beside_the_list");
    host.key("ctrl+PageUp");
    host.wait("#settings.display");
    host.gone("#devices.same");
    host.close();
}
