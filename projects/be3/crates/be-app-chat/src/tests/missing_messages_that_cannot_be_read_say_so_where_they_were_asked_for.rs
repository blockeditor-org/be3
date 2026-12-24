use super::*;

/// A page of missing messages asked for while the device is offline says that it couldn't be loaded,
/// beside the button that asked for it alone.
#[test]
fn missing_messages_that_cannot_be_read_say_so_where_they_were_asked_for() {
    const FAILED: &str = "The messages couldn't be loaded";
    let mut chat = Harness::new(&[(ROSA, "Are you on the train yet?"), (ROSA, "Hello?")]);
    let store = chat.editor.store();
    for time in ["first", "second"] {
        store.miss_log(true);
        for index in 0..150 {
            let missed = message(MORNING, &format!("The {time} time away, {index}"));
            store.log_entry(None, ROSA, missed.encode(), None);
        }
        store.miss_log(false);
        chat.arrive(ROSA, &message(MORNING, "Never mind"));
    }
    chat.run();
    store.set_online(false);
    store.refuse_log_reads(true);
    assert!(!chat.says(FAILED));
    chat.click("chat.gap.153");
    assert!(chat.says(FAILED) && chat.editor.shown("chat.gap.153"));
    chat.snapshot("a_chat_whose_missing_messages_could_not_be_read");

    store.set_online(true);
    store.refuse_log_reads(false);
    chat.run();
    assert!(!chat.says(FAILED));
}
