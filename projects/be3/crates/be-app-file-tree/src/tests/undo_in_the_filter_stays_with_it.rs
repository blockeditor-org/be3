use super::*;

/// Undo in the filter takes back what was typed there, not what was done to the files.
#[test]
fn undo_in_the_filter_stays_with_it() {
    let mut fixture = editor();
    acts(&mut fixture);
    let fixture = &mut fixture;
    fixture.test.click("file-tree.filter");
    fixture.settle();
    fixture.test.type_text("fir");
    fixture.settle();
    let filtered_out = format!("file-tree.{}.row", Uuid::from_u128(6));
    assert!(!fixture.test.shown(&filtered_out));
    assert_eq!(step(fixture, Key::Z, Stepped::Made), None);
    assert!(fixture.test.shown(&filtered_out));

    fixture.test.type_text("fir");
    fixture.settle();
    press(fixture, Key::Escape, Modifiers::NONE);
    press(fixture, Key::Escape, Modifiers::NONE);
    click_with(fixture, Uuid::from_u128(5), Modifiers::NONE);
    assert!(step(fixture, Key::Z, Stepped::Made).is_some());
}
