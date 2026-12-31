use accesskit::Role;

use super::*;

#[test]
fn alt_and_shift_with_an_arrow_move_an_item_of_a_list() {
    let _root = crate::reactive::RootScope::new();
    let mut text = TouchedText::new("- one\n  - under\n- two\n");
    let one = text.at(0, 40.0);
    text.harness.click(one);
    let keys = Modifiers {
        alt: true,
        shift: true,
        ..Modifiers::NONE
    };
    text.harness.key(Key::ArrowDown, keys);
    text.harness.frame(Vec::new());
    assert_eq!(text.text(), "- two\n- one\n  - under\n");
    let said = |text: &TouchedText| {
        let nodes = text.harness.accessible();
        let status = nodes.iter().find(|node| node.role() == Role::Status);
        status.and_then(|node| node.label().map(str::to_owned))
    };
    assert_eq!(said(&text).as_deref(), Some("Moved to line 2, level 1"));
    text.harness.key(Key::ArrowUp, keys);
    text.harness.frame(Vec::new());
    assert_eq!(text.text(), "- one\n  - under\n- two\n");
    text.harness.click(text.at(2, 40.0));
    text.harness.key(Key::Tab, Modifiers::NONE);
    text.harness.frame(Vec::new());
    assert_eq!(text.text(), "- one\n  - under\n  - two\n");
    assert_eq!(said(&text).as_deref(), Some("Moved to line 3, level 2"));
    text.harness.key(Key::ArrowUp, keys);
    text.harness.key(Key::ArrowDown, keys);
    text.harness.frame(Vec::new());
    let again = said(&text).expect("it says it once more");
    assert_eq!(again.trim_end(), "Moved to line 3, level 2");
    text.harness.document_mut().blur();
    text.harness.frame(Vec::new());
    text.harness.click(text.at(2, 40.0));
    assert_eq!(
        said(&text),
        None,
        "it says nothing old as it is come back to"
    );
}
