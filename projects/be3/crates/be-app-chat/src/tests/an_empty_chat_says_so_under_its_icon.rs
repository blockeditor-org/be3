use super::*;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::icons::ICON_MESSAGES_SQUARE;

#[test]
fn an_empty_chat_says_so_under_its_icon() {
    let mut chat = Harness::new(&[]);
    chat.editor.of_kind(
        ChatContent::CONTENT_TYPE,
        ICON_MESSAGES_SQUARE,
        [72, 133, 237],
    );
    chat.run();
    chat.snapshot("an_empty_chat_says_so_under_its_icon");
    chat.editor
        .snapshot_light_and_on_e_paper("an_empty_chat_says_so_under_its_icon");
}
