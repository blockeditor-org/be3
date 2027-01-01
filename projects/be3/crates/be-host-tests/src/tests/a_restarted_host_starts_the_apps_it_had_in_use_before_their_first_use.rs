use super::*;

#[test]
fn a_restarted_host_starts_the_apps_it_had_in_use_before_their_first_use() {
    // A text was open, so its app was in use: once restarted with no tab open, be-host starts
    // it ahead of the next text, as it warmed the apps a workspace would need, and the Running
    // Apps panel lists it before anything opens one.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("Button \"Close tab\"");
    host.wait("Tab \"My files\" selected");
    host.restart();
    host.wait("Tab \"My files\" selected");
    files_does(&mut host, "host-menu");
    host.click("#host.menu.panel.Apps");
    host.wait("#debug.apps.kill.be3.text");
    host.close();
}
