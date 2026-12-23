use super::*;

/// The on-screen keyboard takes the bottom of the screen, and what is over it is laid out in the
/// rest: a field at the bottom of an editor moves above the keyboard its tap opens.
#[test]
fn on_e_paper_a_chats_message_shows_above_the_keyboard_typing_it() {
    let mut host = HostTest::start(Options {
        epaper: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Chat");
    host.run(&["tap", "#chat.draft"]);
    host.wait("#keyboard.close");
    let tree = host.tree();
    let keyboard = host.place("#keyboard.close");
    let draft = host.place("#chat.draft");
    assert!(
        draft.1 + draft.3 <= keyboard.1,
        "the message at {draft:?} shows above the keyboard, whose top row is at {keyboard:?}\n{tree}"
    );
    host.snapshot("on_e_paper_a_chats_message_shows_above_the_keyboard_typing_it");
    host.close();
}
