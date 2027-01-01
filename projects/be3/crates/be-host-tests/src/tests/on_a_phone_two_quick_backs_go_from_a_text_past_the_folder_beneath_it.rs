use super::*;

/// Each back goes a level, however soon it follows the last: the text's, then the zoomed folder's
/// beneath it, which another app shows. The second is let go, or begun, as the text slides away.
#[test]
fn on_a_phone_two_quick_backs_go_from_a_text_past_the_folder_beneath_it() {
    let mut host = HostTest::start(Options::default());
    host.become_a_phone("390x844");
    host.run(&["tap", "TreeItem \"My files\""]);
    host.wait(FOLDER);
    host.pause(600);
    open_add_to_my_files(&mut host);
    host.wait("#picker.page");
    host.pause(600);
    let kind = kind_of_block(&mut host, "Text");
    host.run(&["tap", &kind]);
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
        nothing_open(&mut host);
        host.run(&["tap", "TreeItem \"My files\""]);
        host.wait(FOLDER);
        host.pause(600);
        host.run(&["tap", "TreeItem \"Text\""]);
        host.pause(1000);
        host.wait("Pane \"Text\"");
    }
    host.close();
}
