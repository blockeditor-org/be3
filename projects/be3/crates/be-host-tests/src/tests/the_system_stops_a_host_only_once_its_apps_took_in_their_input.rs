use super::*;

#[test]
fn the_system_stops_a_host_only_once_its_apps_took_in_their_input() {
    // An app not heard from yet may still have a key to take in, so it is waited for though
    // nothing says anything is unsaved.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.run(&["hold", "be3.text"]);
    host.run(&["--no-settle", "type", "Kept"]);
    host.stop();
    host.run(&["--no-settle", "pause", "1000"]);
    host.run(&["--no-settle", "hold", "off"]);
    host.start_again();
    host.click("TreeItem \"Kept\"");
    host.wait("Label value=\"Kept\"");
    host.close();
}
