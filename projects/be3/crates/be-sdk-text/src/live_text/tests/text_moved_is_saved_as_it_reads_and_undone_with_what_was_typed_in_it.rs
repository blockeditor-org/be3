use super::*;

#[test]
fn text_moved_is_saved_as_it_reads_and_undone_with_what_was_typed_in_it() {
    let mut content = note("one\ntwo\nthree\n");
    let text = live(&content);
    let before = content.clone();
    text.edit(Vec::new(), &mut |edit| edit.move_range(0..4, 8));
    let [moved] = &send(&text, &mut content)[..] else {
        panic!("a move is one edit");
    };
    let step = before.step(moved).expect("it changes the text");
    text.edit(Vec::new(), &mut |edit| edit.replace(7, 0, b"!"));
    send(&text, &mut content);
    let words = |content: &Content<Note>| String::from_utf8(live(content).bytes().to_vec());

    let saved = Content::<Note>::from_bytes(&content.to_bytes()).expect("it reads back");
    assert_eq!(words(&saved).as_deref(), Ok("two\none!\nthree\n"));

    content.apply(&step.undo());
    assert_eq!(words(&content).as_deref(), Ok("one!\ntwo\nthree\n"));
    content.apply(&step.redo());
    assert_eq!(words(&content).as_deref(), Ok("two\none!\nthree\n"));
}
