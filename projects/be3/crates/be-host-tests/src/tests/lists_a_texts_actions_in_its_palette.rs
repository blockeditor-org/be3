use super::*;

#[test]
fn lists_a_texts_actions_in_its_palette() {
    // Ctrl+Shift+P with a text's view holding the keyboard opens the one palette the root draws
    // over every app, as be-host's does: the text's actions first, then the workspace's, each
    // under its app's name. The chord or Escape closes it. Choosing one runs it: a canvas's Add a
    // block opens its picker.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.wait("#text.surface");
    let text = host.place("#text.surface");
    let text = format!("{:.0},{:.0}", text.0 + text.2 / 2.0, text.1 + text.3 / 2.0);
    host.run(&["settle"]);
    host.run(&["click", &text]);
    host.run(&["settle"]);
    host.key("ctrl+shift+p");
    host.run(&["settle"]);
    host.type_text("details");
    host.run(&["settle"]);
    host.snapshot("be_root_lists_a_texts_actions_in_its_palette");
    // The chord closes it again, and Escape closes it too.
    host.key("ctrl+shift+p");
    host.run(&["settle"]);
    host.snapshot("be_root_closes_its_palette");
    host.key("ctrl+shift+p");
    host.run(&["settle"]);
    host.key("Escape");
    host.run(&["settle"]);
    host.snapshot("be_root_closes_its_palette");
    add_to_my_files(&mut host, "Canvas");
    host.click("#infinite-canvas.canvas");
    host.run(&["settle"]);
    host.key("ctrl+shift+p");
    host.run(&["settle"]);
    host.type_text("add a block");
    host.run(&["settle"]);
    host.key("Enter");
    host.run(&["settle"]);
    host.snapshot("be_root_runs_an_action_its_palette_lists");
    host.close();
}
