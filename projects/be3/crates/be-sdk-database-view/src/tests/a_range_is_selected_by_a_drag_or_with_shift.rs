use super::*;
use be_sdk_beui::Preferences;

#[test]
fn a_range_is_selected_by_a_drag_or_with_shift() {
    let (mut harness, fields) = words(&[&["a", "b", "c"], &["d", "e", "f"], &["g", "h", "i"]]);
    harness.drag(cell(0, fields[0]), cell(1, fields[1]));
    harness.run();
    assert_eq!(copied_text(&mut harness), ["a\tb\nd\te"]);

    harness.click(cell(2, fields[2]));
    harness.key(Key::ArrowUp, Modifiers::SHIFT);
    harness.key(Key::ArrowLeft, Modifiers::SHIFT);
    assert_eq!(copied_text(&mut harness), ["e\tf\nh\ti"]);
    harness.snapshot("a_range_of_cells");
    harness.set_preferences(Preferences {
        theme: ThemeKind::EPaper,
        ..Preferences::default()
    });
    harness.run();
    harness.snapshot("a_range_of_cells_on_e_paper");

    harness.key(Key::Escape, Modifiers::NONE);
    assert_eq!(copied_text(&mut harness), ["i"]);
}
