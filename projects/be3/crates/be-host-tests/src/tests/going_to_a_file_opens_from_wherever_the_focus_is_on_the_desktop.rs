use super::*;

/// Ctrl+K is the workspace's whatever of it has the keyboard, and types nothing there: a text, a
/// canvas, the files, or nothing in a session just opened, where what is chosen opens too. A
/// program keeps it.
#[test]
fn going_to_a_file_opens_from_wherever_the_focus_is_on_the_desktop() {
    let mut host = HostTest::start(Options {
        desktop: true,
        // A program window's picture is a texture.
        gpu: true,
        ..Options::default()
    });
    new_session(&mut host);
    add_to_my_files(&mut host, "Canvas");
    host.click("#infinite-canvas.canvas");
    host.run(&["settle"]);
    host.key("ctrl+k");
    host.wait("Heading \"New in My files\"");
    host.run(&["settle"]);
    host.snapshot("the_picker_over_a_canvas_on_the_desktop");
    host.key("Escape");
    host.gone("#picker.search");
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("kept");
    ask_and_close(&mut host);
    host.wait("MultilineTextInput value=\"kept\" focused");
    host.click("TreeItem \"kept\"");
    ask_and_close(&mut host);
    host.click("#file-tree.filter");
    ask_and_close(&mut host);

    // The other session is the workspace app's as well, and its key is its own.
    new_session(&mut host);
    host.wait("Heading \"No file open\"");
    go_to(&mut host, "kept");
    host.gone("Heading \"No file open\"");
    assert_eq!(host.count("Tab \"kept\""), 2, "each session has the text");
    go_to(&mut host, "canvas");
    assert_eq!(host.count("Tab \"Canvas\""), 2, "opened from the text");

    host.open_test_window("Test window");
    host.click("#workspace.window");
    host.wait("Button \"Pressed — Test window\"");
    host.key("ctrl+k");
    host.run(&["settle"]);
    assert_eq!(host.count("#picker.search"), 0, "the program has it");
    host.close();
}

fn new_session(host: &mut HostTest) {
    host.click("#desktop.apps");
    host.click("#desktop.apps.sessions.new");
    host.wait("Pane \"Files\"");
    host.run(&["settle"]);
}

/// Opens what `typed` finds first.
fn go_to(host: &mut HostTest, typed: &str) {
    host.key("ctrl+k");
    host.wait("#picker.search");
    host.type_text(typed);
    host.run(&["settle"]);
    host.key("Enter");
    host.gone("#picker.search");
    host.run(&["settle"]);
}

fn ask_and_close(host: &mut HostTest) {
    host.run(&["settle"]);
    host.key("ctrl+k");
    host.wait("#picker.search");
    host.key("Escape");
    host.gone("#picker.search");
}
