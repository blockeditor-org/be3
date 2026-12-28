use super::*;

/// A sheet an app draws keeps clear of the phone's bars, and dims what runs on beneath them.
#[test]
fn on_a_phone_a_sheet_dims_the_page_out_to_the_screens_edges() {
    let mut host = HostTest::start(Options::default());
    host.restart_on_a_phone("TreeItem \"My files\"");
    host.click("#file-tree.6d792d66-696c-6573-2d6f-662d61636374.more");
    host.pause(900);
    host.snapshot("on_a_phone_a_sheet_dims_the_page_out_to_the_screens_edges");
    host.close();
}
