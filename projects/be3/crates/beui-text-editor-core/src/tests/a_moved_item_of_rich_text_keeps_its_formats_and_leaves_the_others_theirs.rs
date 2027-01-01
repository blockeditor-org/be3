use super::*;

#[test]
fn a_moved_item_of_rich_text_keeps_its_formats_and_leaves_the_others_theirs() {
    let mut tester = EditorTester::rich(b"one\ntwo\nthree\nfour");
    tester.execute(EditorCommand::SetSelection {
        anchor: tester.pos(0),
        focus: tester.pos(13),
    });
    tool(&mut tester, "number");
    tester.execute(EditorCommand::SetSelection {
        anchor: tester.pos(4),
        focus: tester.pos(7),
    });
    tool(&mut tester, "bold");
    let before = formatted(&tester);
    move_item(&mut tester, "two", "one", 0);
    assert_eq!(
        formatted(&tester),
        "[list=number]{bold}two{}\n[list=number]one\n[list=number]three\nfour"
    );
    move_item(&mut tester, "one", "four", 1);
    assert_eq!(
        formatted(&tester),
        "[list=number]{bold}two{}\n[list=number]three\n[indent=1,list=number]one\nfour"
    );
    tester.execute(EditorCommand::Undo);
    tester.execute(EditorCommand::Undo);
    assert_eq!(formatted(&tester), before);
}
