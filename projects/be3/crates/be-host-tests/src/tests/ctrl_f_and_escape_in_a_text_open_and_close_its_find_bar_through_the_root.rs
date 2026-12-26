use super::*;

#[test]
fn ctrl_f_and_escape_in_a_text_open_and_close_its_find_bar_through_the_root() {
    // Each key goes from the window through the root, which takes Escape and Ctrl+F for itself
    // where the text does not.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("one two one");
    host.key("ctrl+f");
    host.type_text("one");
    host.wait("value=\"one\"");
    host.key("escape");
    host.gone("#text.find.query");
    // Closed, it gives the keyboard back to the text; opened again, its query is typed over.
    host.key("end");
    host.type_text("!");
    host.wait("one two one!");
    host.key("ctrl+f");
    host.wait("#text.find.query");
    host.click("#text.surface");
    host.key("ctrl+f");
    host.type_text("two");
    host.wait("value=\"two\"");
    host.key("escape");
    host.gone("#text.find.query");
    host.close();
}
