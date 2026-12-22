use super::*;

/// Its editor's dock joins the session's, whose dock joins the desktop's: the text's tab stays the
/// block's own through both.
#[test]
fn a_text_in_a_session_keeps_its_tabs_close_and_its_row_shows_it() {
    let mut host = HostTest::start(Options {
        desktop: true,
        ..Options::default()
    });
    host.click("#desktop.apps");
    host.click("#desktop.apps.sessions.new");
    host.wait("Pane \"Files\"");
    for kind in ["Text", "Canvas"] {
        add_to_my_files(&mut host, kind);
        host.wait(&format!("Tab \"{kind}\" selected"));
        host.run(&["settle"]);
    }
    assert_eq!(
        host.count("Button \"Close tab\""),
        3,
        "the session's, the text's and the canvas's"
    );
    host.click("TreeItem \"Text\"");
    host.wait("Tab \"Text\" selected");
    host.close();
}
