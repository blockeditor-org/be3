use super::*;

#[test]
fn a_row_pointed_at_has_its_tools_over_it() {
    let mut test = alone(WIDE, Page::Buttons);
    reveal(&mut test, "demo.note.1");
    assert!(!test.shown("demo.note.1.delete"));
    test.hover("demo.note.1");
    test.settle();
    assert!(test.shown("demo.note.1.delete"));
    test.snapshot("a_row_pointed_at_has_its_tools_over_it");
}
