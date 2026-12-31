use super::*;

#[test]
fn tab_takes_an_item_deeper_with_what_is_under_it() {
    let tabbed = |text: &str, cursor: usize, direction| {
        let mut tester = EditorTester::with_language(text, TextLanguage::Markdown);
        tester.set_cursor(tester.pos(cursor));
        tester.execute(EditorCommand::IndentSelection(direction));
        String::from_utf8(tester.bytes()).unwrap()
    };
    let (right, left) = (LRDirection::Right, LRDirection::Left);
    let text = "1. a\n2. b\n   - c\n3. d\n";
    let deeper = "1. a\n   1. b\n      - c\n2. d\n";
    assert_eq!(tabbed(text, 8, right), deeper);
    assert_eq!(tabbed(deeper, 12, left), text);
    assert_eq!(
        tabbed(text, 3, right),
        text,
        "the first has none to go under"
    );
    assert_eq!(
        tabbed("1. a\n   3. b\n   4. c\n   5. d\n", 19, left),
        "1. a\n   3. b\n2. c\n   3. d\n",
        "those after it are under it, counted on from where their list began"
    );
    assert_eq!(
        tabbed("- a\n  ```\n  code\n  ```\n", 14, right),
        "- a\n  ```\n    code\n  ```\n",
        "in a line under a marker it is that line's"
    );
    for (text, made) in [
        ("- a\n  1. b\n  2. c\n", "- a\n1. b\n   1. c\n"),
        (
            "9. a\n   1. b\n   2. c\n      - d\n",
            "9. a\n10. b\n    1. c\n       - d\n",
        ),
    ] {
        let at = text.find('b').unwrap();
        assert_eq!(tabbed(text, at, left), made, "c is under b's words");
    }
    let list = "words\n\n  - a\n    - b\n  - c\n";
    for at in [list.find('a').unwrap(), list.find('c').unwrap()] {
        assert_eq!(
            tabbed(list, at, left),
            "words\n\n- a\n  - b\n- c\n",
            "a list indented as a whole comes out as a whole"
        );
    }
    let list = "- a\n- b\n";
    assert_eq!(tabbed(list, 6, left), list);
}
