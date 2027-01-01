use super::*;

#[test]
fn a_finger_held_on_a_message_opens_its_sheet() {
    let mut chat = Harness::new(&[
        (ROSA, "Morning! Is the release still on for today?"),
        (ME, "It is. I'm writing the notes now."),
    ]);
    chat.on_a_phone();
    let (question, mine) = (chat.seq(0), chat.seq(1));
    chat.editor.tap(format!("chat.message.{mine}"));
    chat.run();
    assert!(
        !chat.editor.shown(&format!("chat.message.{mine}.reply")),
        "a finger has no bar"
    );

    chat.hold(&format!("chat.message.{mine}"));
    assert!(chat.says("You, 09:03: It is. I'm writing the notes now."));
    for act in ["react.heart", "reply", "copy", "edit", "delete"] {
        assert!(
            chat.editor
                .shown(&format!("chat.message.{mine}.menu.{act}")),
            "{act}"
        );
    }
    chat.editor.snapshot_looks("the_sheet_of_a_message");
    chat.editor
        .tap(format!("chat.message.{mine}.menu.react.heart"));
    chat.editor.pause(Duration::from_millis(700));
    assert_eq!(
        chat.log().message(mine).unwrap().reactions,
        [("heart".to_owned(), vec![ME])]
    );

    chat.hold(&format!("chat.message.{question}"));
    assert!(
        !chat
            .editor
            .shown(&format!("chat.message.{question}.menu.delete"))
    );
    chat.editor
        .tap(format!("chat.message.{question}.menu.reply"));
    chat.editor.pause(Duration::from_millis(700));
    assert!(chat.editor.shown("chat.replying"));
}
