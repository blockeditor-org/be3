use super::*;

/// The device was away twice, each time longer than a page: a button stands at each place where
/// messages are missing. The page it reads comes in above what was read, which stays where it is,
/// and the button keeps the keyboard until none are missing there.
#[test]
fn earlier_messages_come_in_above_what_is_read_and_their_button_keeps_the_keyboard() {
    let mut chat = Harness::new(&[(ROSA, "Are you on the train yet?"), (ROSA, "Hello?")]);
    let store = chat.editor.store();
    for time in ["first", "second"] {
        store.miss_log(true);
        for index in 0..250 {
            let missed = message(MORNING, &format!("The {time} time away, {index}"));
            store.log_entry(None, ROSA, missed.encode(), None);
        }
        store.miss_log(false);
        chat.arrive(ROSA, &message(MORNING, "Never mind"));
    }
    chat.run();
    let first_away = "chat.gap.2";
    let last_away = "chat.gap.253";
    chat.click(last_away);
    // To the start, where both places show over the page just read.
    chat.editor
        .scroll("chat.message.403", vec2(0.0, -1_000_000.0));
    chat.run();
    for (read, left) in [(403, true), (303, false)] {
        let row = format!("chat.message.{read}");
        let at = chat.top(&row);
        assert!(chat.top(last_away) < at);
        chat.click(last_away);
        assert_eq!(chat.top(&row), at, "what was read stays where it was");
        if left {
            let document = chat.editor.document();
            let button = document.find_test_id(last_away);
            assert!(button.is_some() && document.input().focused() == button);
        }
        chat.editor.scroll(&row, vec2(0.0, -1_000_000.0));
        chat.run();
        assert!(chat.editor.shown(first_away));
        assert_eq!(chat.editor.shown(last_away), left);
    }
}
