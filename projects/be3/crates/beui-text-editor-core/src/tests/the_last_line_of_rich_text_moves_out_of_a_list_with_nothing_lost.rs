use super::*;

#[test]
fn the_last_line_of_rich_text_moves_out_of_a_list_with_nothing_lost() {
    let mut tester = EditorTester::rich(b"one\ntwo\nthree");
    tester.execute(EditorCommand::SelectAll);
    tool(&mut tester, "bullet");
    move_item(&mut tester, "three", "one", 0);
    assert_eq!(
        formatted(&tester),
        "[list=bullet]three\n[list=bullet]one\n[list=bullet]two"
    );
    move_item(&mut tester, "one", "", 0);
    assert_eq!(
        formatted(&tester),
        "[list=bullet]three\n[list=bullet]two\n[list=bullet]one"
    );
}
