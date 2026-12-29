use super::*;

/// Put beside the text shown, from its card's menu in the switcher, a text shows together with it:
/// a tap in either types there.
#[test]
fn two_texts_together_on_a_phone_each_take_what_is_typed() {
    let mut host = HostTest::start(Options::default());
    host.become_a_phone("390x844");
    for words in ["One", "Two"] {
        open_add_to_my_files(&mut host);
        host.wait("#picker.search");
        host.pause(600);
        let kind = kind_of_block(&mut host, "Text");
        host.run(&["tap", &kind]);
        host.pause(600);
        host.wait("MultilineTextInput focused");
        host.type_text(words);
        host.run(&["settle"]);
        if words == "One" {
            host.run(&["tap", "#dock.switch"]);
            host.pause(600);
            host.run(&["tap", "#dock.switcher.tab.1"]);
            host.pause(600);
            host.wait("Pane \"Files\"");
        }
    }
    host.run(&["tap", "#dock.switch"]);
    host.pause(600);
    host.run(&["tap", "#dock.switcher.menu.2"]);
    host.pause(600);
    host.run(&["tap", "#dock.switcher.menu.2.dock.put-beside"]);
    host.pause(600);
    host.snapshot("two_texts_together_on_a_phone");
    for text in ["Two", "One"] {
        host.run(&["tap", &format!("MultilineTextInput value=\"{text}")]);
        host.wait(&format!("MultilineTextInput value=\"{text}\" focused"));
        host.key("ctrl+End");
        host.type_text(" more");
        host.wait(&format!("MultilineTextInput value=\"{text} more\" focused"));
    }
    let tree = host.tree();
    assert!(tree.contains("value=\"Two more\""), "{tree}");
    host.close();
}
