use super::*;

/// Under the root, an app a driver holds back (`drive hold`) counts as settled, as be-host's own
/// UI counts its own: what it asked of the root and the host waits unanswered without keeping
/// the host busy, and once let go it catches up.
#[test]
fn be_root_in_place_of_the_hosts_ui_settles_while_an_app_is_held() {
    let mut host = HostTest::start(Options::default());
    start_adding_to_my_files(&mut host, "Text");
    host.key("ctrl+a");
    host.type_text("Held");
    host.key("Enter");
    host.wait("TreeItem \"Held\"");
    host.click("#text.surface");
    host.type_text("one");
    host.wait("value=\"one\"");

    host.run(&["hold", "be3.text"]);
    host.type_text("two");
    host.run(&["settle"]);
    host.run(&["hold", "off"]);
    host.wait("value=\"onetwo\"");
    host.close();
}
