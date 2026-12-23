use super::*;

#[test]
fn a_text_typed_just_before_the_window_closes_is_kept() {
    // The key is still on its way to its app, so nothing says it is unsaved yet.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_and_close("Kept");
    host.start_again();
    host.click("TreeItem \"Kept\"");
    host.wait("Label value=\"Kept\"");
    host.close();
}
