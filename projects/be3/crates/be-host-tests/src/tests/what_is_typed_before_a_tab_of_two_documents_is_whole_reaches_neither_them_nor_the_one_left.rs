use super::*;

/// A text and a canvas side by side in one tab, shown for the first time since a start while the
/// canvas sends nothing yet (`hold`): the text is drawn long before the tab is whole.
#[test]
fn what_is_typed_before_a_tab_of_two_documents_is_whole_reaches_neither_them_nor_the_one_left() {
    let mut host = HostTest::start(Options::default());
    for app in ["Text", "Canvas"] {
        add_to_my_files(&mut host, app);
    }
    host.run(&["click", "Tab \"Text\"", "right"]);
    host.click("MenuItem \"Add next tab to this tab\"");
    host.wait("Tab \"Canvas +1\" selected");
    let canvas = host.place("#infinite-canvas.canvas");
    let edge = format!(
        "{},{}",
        canvas.0 + canvas.2 * 0.85,
        canvas.1 + canvas.3 / 2.0
    );
    host.run(&["drag", "Tab \"Canvas\"", &edge]);
    host.pause(1000);
    host.wait("#text.surface");
    host.wait("#infinite-canvas.canvas");
    host.wait("Tab \"Canvas +1\"");
    host.click("#text.surface");
    host.type_text("Beside.");
    start_adding_to_my_files(&mut host, "Text");
    host.type_text("Notes");
    host.key("Enter");
    host.click("#text.surface");
    host.type_text("Left.");
    host.run(&["settle"]);
    host.restart();
    host.wait("Tab \"Notes\" selected");
    host.click("#text.surface");
    host.run(&["settle"]);

    host.run(&["step", "on"]);
    host.run(&["hold", "be3.infinite-canvas"]);
    host.run(&["--no-settle", "click", "Tab \"Beside. +1\""]);
    host.gone("#text.surface");
    for letter in ["x", "y", "z"] {
        host.run(&["--no-settle", "pause", "50"]);
        host.run(&["--no-settle", "type", letter]);
    }
    host.run(&["--no-settle", "key", "ctrl+f"]);
    host.gone("#text.surface");
    host.run(&["hold", "off"]);
    host.run(&["step", "off"]);
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    host.wait("MultilineTextInput value=\"Beside.\"");
    // A text never typed in since the start has its window's keys, and no caret.
    host.gone("#text.find.query");
    host.key("ctrl+f");
    host.wait("#text.find.query");
    host.key("Escape");
    host.gone("#text.find.query");
    host.click("Tab \"Notes\"");
    host.wait("MultilineTextInput value=\"Left.\"");

    // A person who goes to the files meanwhile and types there is left to it.
    host.run(&["settle"]);
    host.restart();
    host.wait("Tab \"Notes\" selected");
    host.run(&["settle"]);
    host.run(&["step", "on"]);
    host.run(&["hold", "be3.infinite-canvas"]);
    host.run(&["--no-settle", "click", "Tab \"Beside. +1\""]);
    host.run(&["--no-settle", "pause", "50"]);
    host.run(&["--no-settle", "click", "#file-tree.search"]);
    host.run(&["--no-settle", "pause", "600"]);
    host.run(&["--no-settle", "type", "Can"]);
    host.run(&["hold", "off"]);
    host.run(&["step", "off"]);
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    host.type_text("vas");
    host.wait("value=\"Canvas\" focused");
    host.wait("MultilineTextInput value=\"Beside.\"");
    host.close();
}
