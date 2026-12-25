use super::*;

/// A chat open while the device is away longer than a page then hears the newest page alone. What it
/// showed stays, with a button where messages are missing that reads them a page at a time, the
/// latest first, until none are.
#[test]
fn what_came_while_away_longer_than_a_page_is_read_between_the_rows() {
    let mut chat = Harness::new(&[(ROSA, "Are you on the train yet?"), (ROSA, "Hello?")]);
    let store = chat.editor.store();
    store.miss_log(true);
    for index in 2..152 {
        let missed = message(MORNING, &format!("Message {index}"));
        store.log_entry(None, ROSA, missed.encode(), None);
    }
    store.miss_log(false);
    chat.arrive(ROSA, &message(MORNING, "Never mind"));
    chat.run();
    let shown = |chat: &Harness, row: u64| chat.editor.shown(&format!("chat.message.{row}"));
    assert!(shown(&chat, 0) && shown(&chat, 1) && shown(&chat, 152));
    assert!(!shown(&chat, 151) && chat.editor.shown("chat.gap.2"));
    chat.snapshot("a_chat_with_messages_missing_between_its_rows");

    chat.click("chat.gap.2");
    assert!(shown(&chat, 0) && shown(&chat, 52) && !shown(&chat, 51));
    chat.editor
        .scroll("chat.message.52", vec2(0.0, -1_000_000.0));
    chat.run();
    chat.click("chat.gap.2");
    assert!(!chat.editor.shown("chat.gap.2") && !chat.editor.shown("chat.older"));
    assert_eq!(chat.bodies().len(), 153);
}
