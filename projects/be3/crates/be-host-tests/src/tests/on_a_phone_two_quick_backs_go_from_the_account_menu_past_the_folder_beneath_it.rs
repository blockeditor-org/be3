use super::*;

#[test]
fn on_a_phone_two_quick_backs_go_from_the_account_menu_past_the_folder_beneath_it() {
    let mut host = HostTest::start(Options::default());
    host.become_a_phone("390x844");
    let mut lost = Vec::new();
    for between in [0, 16, 32, 64, 128, 200, 300, 600] {
        host.run(&["tap", "TreeItem \"My files\""]);
        host.wait("#file-tree.back");
        host.pause(600);
        host.run(&["tap", "#file-tree.host-menu"]);
        host.wait("#host.menu.status");
        host.pause(600);
        host.run(&["back"]);
        if between > 0 {
            host.pause(between);
        }
        host.run(&["back"]);
        host.pause(1500);
        assert!(!host.shown("#host.menu.status"), "the menu is gone");
        if host.shown("#file-tree.back") {
            lost.push(between);
            host.run(&["back"]);
            host.pause(1500);
        }
        host.gone("#file-tree.back");
    }
    assert!(
        lost.is_empty(),
        "the second back does nothing this many milliseconds after the first: {lost:?}"
    );
    host.close();
}
