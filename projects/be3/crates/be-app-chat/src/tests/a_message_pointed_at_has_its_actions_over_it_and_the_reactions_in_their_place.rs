use super::*;

#[test]
fn a_message_pointed_at_has_its_actions_over_it_and_the_reactions_in_their_place() {
    let mut chat = Harness::new(&[
        (ROSA, "Morning! Is the release still on for today?"),
        (ME, "It is. I'm writing the notes now."),
        (ME, "They will be up by noon."),
        (ROSA, "Great, I'll check the installers once they're up."),
    ]);
    let (first, mine, last) = (chat.seq(0), chat.seq(2), chat.seq(3));
    let tops =
        |chat: &Harness| [first, mine, last].map(|seq| chat.top(&format!("chat.message.{seq}")));
    let before = tops(&chat);
    assert!(!chat.editor.shown(&format!("chat.message.{mine}.reply")));

    chat.point_at(mine);
    for act in ["reply", "react", "copy", "edit", "delete"] {
        assert!(
            chat.editor.shown(&format!("chat.message.{mine}.{act}")),
            "{act}"
        );
    }
    assert!(
        chat.says("09:06"),
        "the message's own time, which its run doesn't say"
    );
    assert_eq!(tops(&chat), before, "nothing moves");
    chat.snapshot("a_message_pointed_at_has_its_actions_over_it");
    chat.editor.snapshot_looks("a_message_pointed_at");

    chat.click(&format!("chat.message.{mine}.copy"));
    assert_eq!(chat.editor.take_copied("text/plain").len(), 1);

    chat.click(&format!("chat.message.{mine}.react"));
    assert!(!chat.editor.shown(&format!("chat.message.{mine}.reply")));
    chat.snapshot("the_reactions_take_the_place_of_a_messages_actions");

    // Leaving the message lets go of them.
    chat.point_at(last);
    assert!(
        !chat
            .editor
            .shown(&format!("chat.message.{mine}.react.heart"))
    );
    chat.point_at(mine);
    assert!(chat.editor.shown(&format!("chat.message.{mine}.reply")));
}
