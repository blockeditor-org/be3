use super::*;

/// How many nodes a frame places after another device edits the last message of `count`.
fn placed_by_an_edit(count: usize) -> usize {
    let bodies: Vec<String> = (0..count).map(|index| format!("Message {index}")).collect();
    let messages: Vec<(Uuid, &str)> = bodies.iter().map(|body| (ROSA, body.as_str())).collect();
    let mut chat = Harness::new(&messages);
    let edit = ChatEntry::Edit {
        message: count as u64 - 1,
        time: MORNING,
        body: "Edited".to_owned(),
    };
    chat.editor
        .store()
        .log_entry(None, ROSA, edit.encode(), None);
    chat.editor.step(Vec::new());
    assert!(chat.row(count as u64 - 1).contains("edited"));
    let placed = chat.editor.document().performance().latest().work.placed;
    placed
}

#[test]
fn editing_one_message_of_many_lays_out_only_that_message() {
    assert_eq!(placed_by_an_edit(300), placed_by_an_edit(30));
}
