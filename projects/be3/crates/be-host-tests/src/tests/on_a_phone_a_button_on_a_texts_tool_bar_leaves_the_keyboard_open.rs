use super::*;

/// The bar is in a window of its own beside the text's, which has the keyboard.
#[test]
fn on_a_phone_a_button_on_a_texts_tool_bar_leaves_the_keyboard_open() {
    let mut host = HostTest::start(Options::default());
    host.become_a_phone("390x844");
    open_add_to_my_files(&mut host);
    host.wait("#picker.search");
    host.pause(600);
    let kind = kind_of_block(&mut host, "Text");
    host.run(&["tap", &kind]);
    host.pause(600);
    host.wait("MultilineTextInput focused");
    host.run(&["tap", "MultilineTextInput"]);
    let open = "its keyboard shown (ask 1)";
    let state = host.run(&["state"]);
    assert!(state.contains(open), "a tapped text opens it: {state}");
    host.run(&["tap", "#text.format.bold"]);
    let state = host.run(&["state"]);
    assert!(state.contains(open), "it stays as it was: {state}");
    host.type_text("typed");
    host.wait("MultilineTextInput value=\"**typed**\" focused");
    host.close();
}
