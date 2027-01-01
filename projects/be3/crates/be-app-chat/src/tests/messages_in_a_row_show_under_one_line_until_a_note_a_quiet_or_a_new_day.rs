use super::*;

/// The keys of the messages that start a run.
fn heads(chat: &Harness) -> Vec<u64> {
    let keys = chat
        .log()
        .messages()
        .map(|shown| shown.seq)
        .collect::<Vec<_>>();
    keys.into_iter()
        .filter(|key| chat.editor.shown(&format!("chat.head.{key}")))
        .collect()
}

#[test]
fn messages_in_a_row_show_under_one_line_until_a_note_a_quiet_or_a_new_day() {
    const DAY: i64 = 24 * 60 * MINUTE;
    let mut chat = Harness::new(&[]);
    for (author, time, arrival, body) in [
        (ROSA, MORNING - DAY, None, "The installers are signed."),
        (
            ROSA,
            MORNING - DAY + 2 * MINUTE,
            None,
            "I left them on the release page.",
        ),
        (ME, MORNING - DAY + 3 * MINUTE, None, "Thank you!"),
        (
            ROSA,
            MORNING,
            None,
            "Morning! Is the release still on for today?",
        ),
        (
            ROSA,
            MORNING + 4 * MINUTE,
            None,
            "I can check the installers once they are up.",
        ),
        (ROSA, MORNING + 20 * MINUTE, None, "No hurry."),
        (
            ROSA,
            MORNING + 21 * MINUTE,
            Some(MORNING + 30 * MINUTE),
            "Written in the lift.",
        ),
        (
            ME,
            MORNING + 31 * MINUTE,
            None,
            "It is. I'm writing the notes now.",
        ),
    ] {
        let arrival = Some(arrival.unwrap_or(time));
        (chat.editor.store()).log_entry(None, author, message(time, body).encode(), arrival);
    }
    chat.run();
    // Another author, a new day, a long quiet and something to say of when it came each start one.
    assert_eq!(heads(&chat), [0, 2, 3, 5, 6, 7]);
    assert_eq!(chat.row(1), "I left them on the release page.");
    assert!(chat.says("Yesterday"));
    assert!(chat.says("Today"));
    chat.snapshot("messages_in_a_row_show_under_one_line");
    chat.editor.snapshot_looks("runs_of_messages");
    chat.on_a_phone();
    chat.snapshot("runs_of_messages_on_a_phone");
}
