use super::*;

fn looks_up(host: &mut HostTest, said: &str) {
    host.click("\"Look Up\"");
    host.wait(said);
    host.wait("Open English WordNet");
}

/// The editors ask their host, which reads the one dictionary staged beside them: a form of a word
/// is found by the word it is of.
#[test]
fn a_word_selected_in_a_text_and_a_chat_is_looked_up_in_be3s_dictionary() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("mice");
    host.run(&["click", "\"mice\"", "double"]);
    host.run(&["click", "\"mice\"", "right"]);
    looks_up(&mut host, "gnawing");
    host.snapshot("a_word_looked_up_in_a_text");
    host.key("Escape");
    host.gone("gnawing");

    add_to_my_files(&mut host, "Chat");
    host.click("#chat.draft");
    host.type_text("Haus");
    host.click("#chat.send");
    host.wait("\"Haus\"");
    host.synced();
    host.run(&["click", "\"Haus\"", "double"]);
    host.run(&["click", "\"Haus\"", "right"]);
    looks_up(&mut host, "in the English dictionary");
    host.close();
}
