use super::*;

const NAME: &str = "TextInput \"Name\" value=\"Chat\"";

#[test]
fn makes_a_block_its_expanded_picker_offers() {
    // Under the root, the files' New slides over to every kind of block, and the kind pressed there
    // is made in My files: a chat, which the files offer to name.
    let mut host = HostTest::start(Options::default());
    host.run(&["settle"]);
    open_add_to_my_files(&mut host);
    host.click("#picker.every");
    // The page slides in.
    host.pause(600);
    host.run(&["settle"]);
    host.snapshot("be_root_shows_its_pickers_card_of_every_type");
    choose_type(&mut host, "Chat");
    host.wait(NAME);
    host.key("Enter");
    host.gone(NAME);
    host.wait("TreeItem \"Chat\"");
    host.close();
}
