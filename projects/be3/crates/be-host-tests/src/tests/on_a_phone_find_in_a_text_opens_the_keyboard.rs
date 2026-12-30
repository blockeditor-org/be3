use super::*;

/// Find is in the menu of the text's page, a sheet that has the focus while it is up.
#[test]
fn on_a_phone_find_in_a_text_opens_the_keyboard() {
    let mut host = HostTest::start(Options::default());
    host.become_a_phone("411x844");
    open_add_to_my_files(&mut host);
    host.wait("#picker.search");
    host.pause(600);
    let text = kind_of_block(&mut host, "Text");
    tap(&mut host, &text);
    host.pause(600);
    host.wait("MultilineTextInput focused");
    tap(&mut host, "MultilineTextInput");
    host.type_text("a word");
    tap(&mut host, "#dock.menu");
    host.pause(600);
    tap(&mut host, "#dock.menu.text.replace");
    host.pause(600);
    host.wait("#text.find.query");
    let state = host.run(&["state"]);
    assert!(state.contains("its keyboard shown"), "{state}");
    host.type_text("word");
    host.wait("value=\"word\" focused");
    host.close();
}
