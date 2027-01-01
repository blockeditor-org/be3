use be_sdk_beui::beui::{Key, Modifiers};

use super::*;

#[test]
fn the_draft_grows_with_its_lines_and_says_what_it_is() {
    let mut chat = Harness::new(&[(ROSA, "What do we need?"), (ME, "A list")]);
    let (question, mine) = (chat.seq(0), chat.seq(1));
    let height = |chat: &Harness| chat.editor.rect_of("chat.draft").height();
    let one = height(&chat);

    chat.act(question, "reply");
    chat.type_text("Milk");
    for line in ["Bread", "Coffee"] {
        chat.editor.key(Key::Enter, Modifiers::SHIFT);
        chat.type_text(line);
    }
    assert!(
        height(&chat) > one,
        "{} is no more than {one}",
        height(&chat)
    );
    chat.editor.snapshot_looks("a_reply_of_several_lines");
    chat.editor.key(Key::Enter, Modifiers::NONE);
    chat.run();
    assert_eq!(chat.bodies().last().unwrap(), "Milk\nBread\nCoffee");
    assert_eq!(height(&chat), one);

    chat.act(mine, "edit");
    assert!(chat.says("Editing your message"));
    chat.snapshot("an_edit_says_so_over_the_draft");
    chat.click("chat.edit.cancel");
    assert_eq!(chat.draft(), "Message");
}
