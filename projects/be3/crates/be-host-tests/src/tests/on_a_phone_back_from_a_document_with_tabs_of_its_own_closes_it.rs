use super::*;

/// The demo's dock shows as tabs of the workspace, and one of them that cannot close is what it opens
/// on: going back from it to the files still closes the demo.
#[test]
fn on_a_phone_back_from_a_document_with_tabs_of_its_own_closes_it() {
    let mut host = HostTest::start(Options::default());
    open_beui_demo(&mut host);
    host.run(&["resize", "390x800"]);
    host.wait("#demo.catalog.Docking");
    host.run(&["back"]);
    host.pause(1000);
    host.wait("TreeItem \"beui demo\"");
    host.wait("Button \"No open tabs\"");
    host.close();
}
