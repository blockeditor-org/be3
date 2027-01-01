use be_sdk_beui::beui::{Key, Modifiers};

use super::*;

#[test]
fn the_keyboard_reaches_every_action_of_a_message() {
    let mut chat = Harness::new(&[(ROSA, "Is the build green?"), (ME, "Not yet")]);
    let (question, mine) = (chat.seq(0), chat.seq(1));
    let press = |chat: &mut Harness, key: Key| {
        chat.editor.key(key, Modifiers::NONE);
        chat.run();
    };
    chat.click("chat.draft");
    let mut steps = 0;
    while !chat.editor.shown(&format!("chat.message.{mine}.reply")) {
        steps += 1;
        assert!(steps < 6, "Tab reaches the newest message");
        press(&mut chat, Key::Tab);
    }
    press(&mut chat, Key::ArrowUp);
    assert!(chat.editor.shown(&format!("chat.message.{question}.reply")));
    assert!(!chat.editor.shown(&format!("chat.message.{mine}.reply")));

    // Into the bar, over to React, and among the reactions.
    press(&mut chat, Key::Tab);
    press(&mut chat, Key::ArrowRight);
    press(&mut chat, Key::Enter);
    assert!(
        chat.editor
            .shown(&format!("chat.message.{question}.react.heart"))
    );
    press(&mut chat, Key::Escape);
    assert!(chat.editor.shown(&format!("chat.message.{question}.react")));
    press(&mut chat, Key::Enter);
    press(&mut chat, Key::ArrowRight);
    press(&mut chat, Key::Enter);
    assert_eq!(
        chat.log().message(question).unwrap().reactions,
        [("heart".to_owned(), vec![ME])]
    );
    assert!(
        chat.editor.shown(&format!("chat.message.{question}.reply")),
        "the keyboard is in the bar again"
    );

    // Reply sends it to the draft.
    press(&mut chat, Key::ArrowLeft);
    press(&mut chat, Key::Enter);
    chat.type_text("Almost");
    press(&mut chat, Key::Enter);
    let reply = chat
        .log()
        .messages()
        .last()
        .map(|shown| (shown.body.clone(), shown.reply_to));
    assert_eq!(reply, Some((Some("Almost".to_owned()), Some(question))));
}
