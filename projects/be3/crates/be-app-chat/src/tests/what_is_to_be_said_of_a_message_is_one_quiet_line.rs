use super::*;

/// The states the log shows a message in, together as they look.
#[test]
fn what_is_to_be_said_of_a_message_is_one_quiet_line() {
    let ana = Uuid::from_u128(0xa4a0_0000_0000_4000_8000_0000_0000_0008);
    let mut chat = Harness::trusting(
        &[
            (ROSA, "Who has the keys to the lab?"),
            (ana, "I might, with a new phone"),
            (ROSA, "Something a manager took out"),
            (ROSA, "Lunch at noon?"),
            (ME, "Sounds good"),
        ],
        &[(ana, Signer::Changed)],
    );
    let (gone, lunch, mine) = (chat.seq(2), chat.seq(3), chat.seq(4));
    chat.editor.store().redact_entry(None, gone);
    chat.arrive(
        ROSA,
        &ChatEntry::Edit {
            message: lunch,
            time: MORNING + 10 * MINUTE,
            body: "Lunch at one?".to_owned(),
        },
    );
    chat.editor.store().refuse_appends(Some("no access"));
    chat.act(mine, "delete");
    chat.send("See you there");
    chat.editor.store().refuse_appends(None);
    chat.editor.store().hold_appends(true);
    chat.act(lunch, "reply");
    chat.send("One it is");
    chat.editor.leave();
    chat.run();
    for said in [
        "key changed",
        "Removed, not by its author",
        "edited",
        "Not deleted: no access",
        "Not sent",
        "Sending",
    ] {
        assert!(chat.says(said), "{said}");
    }
    chat.editor.snapshot_looks("the_states_of_a_message");
}
