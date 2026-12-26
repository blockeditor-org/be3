use super::*;

/// Each back goes a level, however soon it follows the last: the text's, then the zoomed folder's
/// beneath it, which another app shows. The second is let go, or begun, as the text slides away.
#[test]
fn on_a_phone_two_quick_backs_go_from_a_text_past_the_folder_beneath_it() {
    let mut host = HostTest::start(Options::default());
    host.run(&["resize", "390x844"]);
    host.run(&["tap", "TreeItem \"My files\""]);
    host.wait("#file-tree.back");
    host.click(NEW);
    host.wait("MenuItem \"Text\"");
    host.pause(600);
    host.run(&["tap", "MenuItem \"Text\""]);
    host.pause(600);
    host.wait("Pane \"Text\"");

    let swipe: &[&[&str]] = &[&["back", "left"], &["back", "1"], &["back", "commit"]];
    let press: &[&[&str]] = &[&["back"]];
    for (backs, between) in [
        (swipe, 0),
        (swipe, 16),
        (swipe, 100),
        (press, 0),
        (press, 16),
    ] {
        for _ in 0..2 {
            for step in backs {
                host.run(step);
            }
            if between > 0 {
                host.pause(between);
            }
        }
        host.pause(1500);
        let at = format!("two backs {between} ms apart: {backs:?}");
        assert!(!host.shown("Pane \"Text\""), "the text is gone after {at}");
        assert!(
            host.shown("TreeItem \"My files\""),
            "the folder's zoom is gone too after {at}"
        );
        host.wait("Button \"No open tabs\"");
        host.run(&["tap", "TreeItem \"My files\""]);
        host.wait("#file-tree.back");
        host.pause(600);
        host.run(&["tap", "TreeItem \"Text\""]);
        host.pause(1000);
        host.wait("Pane \"Text\"");
    }
    host.close();
}
