use super::*;

const NAME: &str = "TextInput \"Name\" value=\"Chat\"";

#[test]
fn makes_a_block_its_expanded_picker_offers() {
    // Under the root, the files' New menu's picker grows as it
    // lists every kind of block (it fits itself to them, and the frame that draws it at that size
    // follows), and the kind pressed there
    // is made in My files: a chat, which the files offer to name.
    let mut host = HostTest::start(Options::default());
    host.run(&["settle"]);
    host.click(NEW);
    host.click(NEW_IN_MY_FILES);
    host.click("#picker.new.every");
    host.run(&["settle"]);
    host.snapshot("be_root_shows_its_pickers_card_of_every_type");
    choose_type(&mut host, "Chat");
    host.wait(NAME);
    host.key("Enter");
    host.gone(NAME);
    host.wait("TreeItem \"Chat\"");
    host.close();
}
