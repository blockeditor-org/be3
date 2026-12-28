use super::*;
use crate::native::Document;

#[test]
fn a_row_moved_to_the_same_place_in_another_list_is_still_told_of() {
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
    let mut dump = beui_core::program::accessibility_dump::AccessibilityDump::new();
    let mut shown = |harness: &mut Harness| {
        let output = harness.frame(Vec::new());
        dump.update(output.accessibility_tree("Test", VIEWPORT));
        dump.rendered().text().to_owned()
    };
    assert!(shown(&mut harness).contains("row"));

    // To a list placed after the one it leaves, then to one placed before.
    for (from, to, name) in [(first, second, "renamed"), (second, first, "again")] {
        let document = harness.document_mut();
        document.remove_child(from, row.id());
        document.append_child(to, row.id(), ItemSize::Intrinsic);
        shown(&mut harness);
        harness.document_mut().set_text(row, name);
        assert!(shown(&mut harness).contains(name), "{name}");
    }
    harness.document_mut().remove_child(first, row.id());
    assert!(!shown(&mut harness).contains("again"));
}
