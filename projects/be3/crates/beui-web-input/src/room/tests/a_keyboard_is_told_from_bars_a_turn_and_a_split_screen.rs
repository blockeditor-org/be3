use crate::room::Room;

#[test]
fn a_keyboard_is_told_from_bars_a_turn_and_a_split_screen() {
    let mut room = Room::default();
    let (none, wanted) = (false, true);
    for (what, width, height, keyboard, covered) in [
        ("opened under the browser's bar", 390.0, 700.0, none, 0.0),
        ("the keyboard comes up", 390.0, 420.0, wanted, 280.0),
        ("Back takes it and the bar", 390.0, 756.0, wanted, 0.0),
        ("the bar shows again", 390.0, 700.0, wanted, 0.0),
        (
            "the keyboard comes up under it",
            390.0,
            420.0,
            wanted,
            336.0,
        ),
        ("turned with it", 844.0, 150.0, wanted, 200.0),
        ("a bar goes there", 844.0, 200.0, wanted, 150.0),
        ("Back takes it there", 844.0, 340.0, wanted, 0.0),
        ("it comes up there", 844.0, 150.0, wanted, 200.0),
        ("no field wants it", 844.0, 340.0, none, 0.0),
        ("turned back", 390.0, 700.0, none, 0.0),
        ("over another app", 390.0, 380.0, none, 0.0),
        ("a field there", 390.0, 380.0, wanted, 0.0),
        ("the keyboard there", 390.0, 200.0, wanted, 180.0),
        ("beside another app", 260.0, 500.0, none, 0.0),
        ("a pinch rounds the width", 260.4, 500.0, wanted, 0.0),
        ("the keyboard beside it", 260.0, 240.0, wanted, 260.0),
    ] {
        assert_eq!(room.covered(width, height, keyboard), covered, "{what}");
    }
}
