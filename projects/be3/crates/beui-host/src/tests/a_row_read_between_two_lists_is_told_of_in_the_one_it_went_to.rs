use super::*;
use crate::native::Document;

/// The tree is read, as the inspector does, after a row goes to another list and before it is laid
/// out there.
#[test]
fn a_row_read_between_two_lists_is_told_of_in_the_one_it_went_to() {
    let mut document = Document::new();
    let lists = document.create_list(Direction::Vertical, 0.0);
    let [first, second] = [(); 2].map(|()| {
        let list = document.create_list(Direction::Vertical, 0.0);
        document.append_child(lists, list.id(), ItemSize::Intrinsic);
        list
    });
    let row = document.create_text("row".to_owned(), 14.0, Color32::WHITE);
    document.append_child(first, row.id(), ItemSize::Intrinsic);
    document.set_root(lists.id());
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let says = |harness: &Harness, text: &str| {
        let nodes = harness.accessible();
        nodes.iter().any(|node| node.value() == Some(text))
    };

    for (from, to, name) in [(first, second, "renamed"), (second, first, "again")] {
        let document = harness.document_mut();
        document.remove_child(from, row.id());
        document.append_child(to, row.id(), ItemSize::Intrinsic);
        harness.accessible();
        harness.frame(Vec::new());
        harness.document_mut().set_text(row, name);
        harness.frame(Vec::new());
        assert!(says(&harness, name), "{name}");
    }
}
