use super::*;

#[test]
fn keys_go_to_the_ends_of_what_is_filled_and_select_rows_and_columns() {
    let (mut harness, _) = words(&[&["a", "b"], &["c", "d"], &["", "e"], &["f", ""]]);
    let mut pressed = |key: Key, modifiers: Modifiers| {
        harness.key(key, modifiers);
        harness.run();
        copied_text(&mut harness).join("")
    };
    let both = Modifiers {
        shift: true,
        ..Modifiers::CTRL
    };
    pressed(Key::Tab, Modifiers::NONE);
    assert_eq!(
        pressed(Key::ArrowDown, Modifiers::NONE),
        "a",
        "the first key selects a cell"
    );
    assert_eq!(pressed(Key::ArrowDown, Modifiers::CTRL), "c");
    assert_eq!(pressed(Key::ArrowDown, Modifiers::CTRL), "f");
    assert_eq!(pressed(Key::Home, Modifiers::CTRL), "a");
    assert_eq!(pressed(Key::ArrowDown, both), "a\nc");
    assert_eq!(pressed(Key::End, Modifiers::NONE), "b");
    assert_eq!(pressed(Key::Space, Modifiers::SHIFT), "a\tb");
    assert_eq!(pressed(Key::Space, Modifiers::CTRL), "a\nc\n\nf");
    assert_eq!(pressed(Key::A, Modifiers::CTRL), "a\tb\nc\td\n\te\nf\t");
}
