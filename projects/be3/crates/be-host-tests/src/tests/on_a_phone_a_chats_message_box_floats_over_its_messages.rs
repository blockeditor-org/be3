use super::*;

/// The box is as wide as the page whatever it holds, as high as what it holds wraps to at that
/// width, and the last message stands clear of it.
#[test]
fn on_a_phone_a_chats_message_box_floats_over_its_messages() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Chat");
    host.become_a_phone("390x700");
    host.wait("#chat.draft");
    for line in 1..=9 {
        host.click("#chat.draft");
        host.type_text(&format!(
            "Message {line}, long enough to be quoted over more than one line of a phone"
        ));
        host.click("#chat.send");
    }
    host.pause(900);
    host.run(&["settle"]);
    let alone = host.place("#chat.draft");
    let send = host.place("#chat.send");
    host.snapshot("on_a_phone_a_chats_message_box_floats_over_its_messages");

    host.click("#chat.message.8.reply");
    host.wait("#chat.replying");
    host.pause(900);
    host.run(&["settle"]);
    let tree = host.tree();
    let quote = host.place("#chat.replying");
    let draft = host.place("#chat.draft");
    assert!(
        quote.1 + quote.3 <= draft.1 && draft.1 + draft.3 <= 700.0,
        "the quote at {quote:?} wraps over the message at {draft:?}, both on the screen\n{tree}"
    );
    assert_eq!(draft.2, alone.2, "the message is as wide with a quote\n{tree}");
    assert_eq!(host.place("#chat.send").0, send.0, "as is the box\n{tree}");
    host.snapshot("on_a_phone_a_chats_message_box_quotes_what_it_replies_to");
    host.click("#chat.attach");
    host.pause(900);
    host.run(&["settle"]);
    host.snapshot("on_a_phone_a_sheet_lies_over_a_chats_message_box");
    host.close();
}
