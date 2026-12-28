use super::*;

/// Ctrl+K is the workspace's, and Tab goes into it: as it starts, once its only document is
/// closed, after Escape and after a press on the ground where documents open. On a phone nothing
/// of that brings its keyboard up.
#[test]
fn the_workspaces_keys_work_with_no_document_open_and_nothing_focused() {
    let mut host = HostTest::start(Options::default());
    quick_open_and_close(&mut host);
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.wait("MultilineTextInput focused");
    host.click("#dock.tab.2.close");
    host.gone("MultilineTextInput");
    quick_open_and_close(&mut host);
    host.key("Escape");
    quick_open_and_close(&mut host);
    host.wait("Window \"be-host\" focused");
    host.key("Tab");
    host.gone("Window \"be-host\" focused");
    host.key("Escape");
    host.click("Heading \"No file open\"");
    quick_open_and_close(&mut host);
    host.become_a_phone("390x844");
    quick_open_and_close(&mut host);
    let state = host.run(&["state"]);
    assert!(
        !state.contains("its keyboard shown"),
        "nothing focused brings the keyboard up: {state}"
    );
    host.close();
}

fn quick_open_and_close(host: &mut HostTest) {
    host.run(&["settle"]);
    host.key("ctrl+k");
    host.wait("#root.palette.search");
    host.key("Escape");
    host.gone("#root.palette.search");
}
