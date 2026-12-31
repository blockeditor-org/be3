use super::*;

/// A list under a paragraph is one only while it begins with 1.
#[test]
fn a_moved_item_numbers_the_lists_it_left_and_joined() {
    let moved = |text: &str, item: &str, to: &str, depth| {
        let mut tester = EditorTester::with_language(text, TextLanguage::Markdown);
        move_item(&mut tester, item, to, depth);
        String::from_utf8(tester.bytes()).unwrap()
    };
    assert_eq!(
        moved("Steps:\n1. a\n2. b\n3. c\n", "1. a", "3. c", 0),
        "Steps:\n1. b\n2. a\n3. c\n"
    );
    assert_eq!(
        moved("4. a\n5. b\n6. c\n\nApart\n\n- x\n", "5. b", "- x", 0),
        "4. a\n5. c\n\nApart\n\n1. b\n- x\n"
    );
    assert_eq!(
        moved("1. a\n1. b\n1. c\n", "1. c", "1. a", 0),
        "1. c\n1. a\n1. b\n"
    );
    assert_eq!(
        moved("8. a\n9. b\n   - under\n", "8. a", "", 0),
        "8. b\n   - under\n9. a\n"
    );
    let apart = "3. a\n4. b\n\nApart\n\n1. x\n2. y\n# Title\n";
    assert_eq!(
        moved(apart, "3. a", "# Title", 0),
        "3. b\n\nApart\n\n1. x\n2. y\n3. a\n# Title\n",
        "a list goes on from the number it began with, though that one left"
    );
    assert_eq!(
        moved(
            "- x\n\nApart\n\n9. b\n   - under\n10. c\n",
            "- x",
            "9. b",
            0
        ),
        "\nApart\n\n- x\n9. b\n   - under\n10. c\n"
    );
}
