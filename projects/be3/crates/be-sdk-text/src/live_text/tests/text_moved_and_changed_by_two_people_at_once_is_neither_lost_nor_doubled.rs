use std::ops::Range;

use super::*;

/// What both have of `text` once `first`'s edit and then `second`'s are in it, neither having
/// seen the other's.
fn at_once(
    text: &str,
    first: impl Fn(&mut dyn beui_text_editor_core::DocumentEdit),
    second: impl Fn(&mut dyn beui_text_editor_core::DocumentEdit),
) -> String {
    let mut content = note(text);
    let (left, right) = (live(&content), live(&content));
    left.edit(Vec::new(), &mut |edit| first(edit));
    right.edit(Vec::new(), &mut |edit| second(edit));
    assert_eq!(send(&left, &mut content).len(), 1);
    assert_eq!(send(&right, &mut content).len(), 1);
    left.adopt(&content);
    right.adopt(&content);
    assert_eq!(left.bytes(), right.bytes());
    String::from_utf8(left.bytes().to_vec()).expect("it is text")
}

#[test]
fn text_moved_and_changed_by_two_people_at_once_is_neither_lost_nor_doubled() {
    let text = "one\ntwo\nthree\n";
    let (one, two, end) = (0..4, 4..8, text.len());
    let moves = |range: Range<usize>, to: usize| {
        move |edit: &mut dyn beui_text_editor_core::DocumentEdit| edit.move_range(range.clone(), to)
    };

    let typed = "two\nthree\none!\n";
    let types = |edit: &mut dyn beui_text_editor_core::DocumentEdit| edit.replace(3, 0, b"!");
    assert_eq!(at_once(text, moves(one.clone(), end), types), typed);
    assert_eq!(at_once(text, types, moves(one.clone(), end)), typed);

    let last = at_once(text, moves(one.clone(), end), moves(one.clone(), 8));
    assert_eq!(last, "two\none\nthree\n", "moved by both, the later stands");

    let beside_two = "one\nthree\n";
    let deletes = |edit: &mut dyn beui_text_editor_core::DocumentEdit| edit.replace(4, 4, b"");
    assert_eq!(at_once(text, deletes, moves(one.clone(), 8)), beside_two);
    assert_eq!(at_once(text, moves(one, 8), deletes), beside_two);

    let gone = at_once(text, moves(two, end), deletes);
    assert_eq!(gone, beside_two, "deleted as it moved, it is gone");
}
