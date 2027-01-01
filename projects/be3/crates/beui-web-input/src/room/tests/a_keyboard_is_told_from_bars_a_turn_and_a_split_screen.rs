use crate::room::Room;

#[test]
fn a_keyboard_is_told_from_bars_a_turn_and_a_split_screen() {
    let mut room = Room::default();
    let (none, wanted) = (false, true);
    for (what, width, height, keyboard, covered) in [
        ("opened under the browser's bar", 390.0, 700.0, none, false),
        ("the keyboard comes up", 390.0, 420.0, wanted, true),
        ("Back takes it and the bar", 390.0, 756.0, wanted, false),
        ("the bar shows again", 390.0, 700.0, wanted, false),
        ("the keyboard comes up under it", 390.0, 420.0, wanted, true),
        ("turned with it", 844.0, 150.0, wanted, true),
        ("a bar goes there", 844.0, 200.0, wanted, true),
        ("Back takes it there", 844.0, 340.0, wanted, false),
        ("it comes up there", 844.0, 150.0, wanted, true),
        ("no field wants it", 844.0, 340.0, none, false),
        ("turned back", 390.0, 700.0, none, false),
        ("over another app", 390.0, 380.0, none, false),
        ("a field there", 390.0, 380.0, wanted, false),
        ("the keyboard there", 390.0, 200.0, wanted, true),
        ("beside another app", 260.0, 500.0, none, false),
        ("a pinch rounds the width", 260.4, 500.0, wanted, false),
        ("the keyboard beside it", 260.0, 240.0, wanted, true),
    ] {
        assert_eq!(room.covered(width, height, keyboard), covered, "{what}");
    }
}
