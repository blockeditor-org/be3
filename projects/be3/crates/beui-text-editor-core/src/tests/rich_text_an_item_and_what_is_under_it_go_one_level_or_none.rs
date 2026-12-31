use super::*;

#[test]
fn rich_text_an_item_and_what_is_under_it_go_one_level_or_none() {
    let mut tester = EditorTester::rich(b"one\ntwo\nthree");
    tester.execute(EditorCommand::SelectAll);
    tool(&mut tester, "number");
    let mut indent = |line: usize, direction| {
        let at = [0, 4, 8][line];
        tester.set_cursor(tester.pos(at));
        tester.execute(EditorCommand::IndentSelection(direction));
        formatted(&tester)
    };
    let (right, left) = (LRDirection::Right, LRDirection::Left);
    let under = "[list=number]one\n[list=number]two\n[indent=1,list=number]three";
    assert_eq!(indent(2, right), under);
    assert_eq!(indent(1, left), under, "two can go no further back");
    let deepest = "[list=number]one\n[indent=3,list=number]two\n[indent=4,list=number]three";
    for _ in 0..3 {
        indent(1, right);
    }
    assert_eq!(indent(1, right), deepest, "three can go no deeper");
    for _ in 0..3 {
        indent(1, left);
    }
    assert_eq!(formatted(&tester), under);
}
