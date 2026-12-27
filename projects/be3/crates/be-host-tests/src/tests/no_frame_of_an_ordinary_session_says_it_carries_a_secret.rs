use super::*;

/// The root, the workspace and an app opened, typed and pasted in, and the host started again with
/// the account it kept: a frame that said it carries a secret would keep the rest from recording.
#[test]
fn no_frame_of_an_ordinary_session_says_it_carries_a_secret() {
    let mut host = HostTest::start(Options {
        secrets: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Typed");
    host.run(&["clipboard", " and pasted"]);
    host.key("ctrl+v");
    host.click("#file-tree.host-menu");
    host.click("#host.menu.accounts");
    host.wait("Button \"Add account\"");
    host.key("Escape");
    host.run(&["settle"]);
    assert_eq!(host.secrets(), []);

    host.restart();
    host.run(&["settle"]);
    assert_eq!(host.secrets(), []);
    host.close();
}
