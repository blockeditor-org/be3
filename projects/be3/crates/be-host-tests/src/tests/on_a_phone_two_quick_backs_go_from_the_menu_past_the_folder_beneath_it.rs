use super::*;

const MENU: &str = "#dock.menu.child.file-tree.container.settings";

#[test]
fn on_a_phone_two_quick_backs_go_from_the_menu_past_the_folder_beneath_it() {
    let mut host = HostTest::start(Options::default());
    host.become_a_phone("390x844");
    let mut lost = Vec::new();
    for between in [0, 16, 32, 64, 128, 200, 300, 600] {
        host.run(&["tap", "TreeItem \"My files\""]);
        host.wait(FOLDER);
        host.pause(600);
        host.run(&["tap", "#dock.menu"]);
        host.wait(MENU);
        host.pause(600);
        host.run(&["back"]);
        if between > 0 {
            host.pause(between);
        }
        host.run(&["back"]);
        host.pause(1500);
        assert!(!host.shown(MENU), "the menu is gone");
        if host.shown(FOLDER) {
            lost.push(between);
            host.run(&["back"]);
            host.pause(1500);
        }
        host.gone(FOLDER);
    }
    assert!(
        lost.is_empty(),
        "the second back does nothing this many milliseconds after the first: {lost:?}"
    );
    host.close();
}
