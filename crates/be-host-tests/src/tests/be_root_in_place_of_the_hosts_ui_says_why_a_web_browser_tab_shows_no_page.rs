use super::*;

#[test]
fn be_root_in_place_of_the_hosts_ui_says_why_a_web_browser_tab_shows_no_page() {
    // The test makes a Web Browser Tab; the tab's web view fails as under be-host, and its page
    // says why in its place.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Web Browser Tab");
    host.run(&["settle"]);
    host.snapshot("be_root_says_why_a_web_browser_tab_shows_no_page");
    host.close();
}
