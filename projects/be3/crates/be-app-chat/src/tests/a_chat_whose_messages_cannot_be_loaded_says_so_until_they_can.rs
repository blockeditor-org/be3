use super::*;

/// On a device that is offline and never read the chat, it says that its messages can't be loaded
/// rather than that there are none, over what is written meanwhile; they show once it can read
/// them, or it says that there are none.
#[test]
fn a_chat_whose_messages_cannot_be_loaded_says_so_until_they_can() {
    const UNREAD: &str = "The messages can't be loaded now";
    const NONE: &str = "No messages yet";
    let with_messages = Harness::new(&[(ROSA, "Are you on the train yet?")]);
    let empty = Harness::new(&[]);
    for (seen, messages) in [(with_messages, 1), (empty, 0)] {
        let store = seen.editor.store();
        store.refuse_log_reads(true);
        store.set_online(false);
        let mut chat = seen.reopened();
        assert!(chat.says(UNREAD) && !chat.says(NONE));
        if messages > 0 {
            chat.write("The signal keeps dropping");
            chat.click("chat.send");
            let kept = chat.kept(0);
            assert!(chat.row(&kept).contains("Sending"));
            chat.snapshot("a_chat_whose_messages_cannot_be_loaded_says_so");
        }

        store.set_online(true);
        store.refuse_log_reads(false);
        chat.run();
        assert!(!chat.says(UNREAD));
        assert_eq!(chat.says(NONE), messages == 0);
        assert_eq!(chat.bodies().len(), 2 * messages);
    }
}
