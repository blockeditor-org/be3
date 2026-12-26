use super::*;

#[test]
fn a_text_just_typed_in_is_kept_as_the_system_stops_the_host() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.run(&["--no-settle", "type", "Kept"]);
    host.stop();
    host.start_again();
    host.click("TreeItem \"Kept\"");
    host.wait("Label value=\"Kept\"");
    host.close();
}
