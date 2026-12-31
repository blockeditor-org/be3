use crate::room::Room;

#[test]
fn a_keyboard_is_told_from_bars_a_turn_and_a_split_screen() {
    let mut room = Room::default();
    for (what, width, height, covered) in [
        (
            "the page opens under the browser's bar",
            390.0,
            700.0,
            false,
        ),
        ("the keyboard comes up", 390.0, 420.0, true),
        ("it goes, and the bar with it", 390.0, 756.0, false),
        ("the bar shows again", 390.0, 700.0, false),
        ("the keyboard comes up under it", 390.0, 420.0, true),
        ("turned, with the keyboard gone", 844.0, 340.0, false),
        ("the keyboard there", 844.0, 150.0, true),
        ("turned back", 390.0, 700.0, false),
        ("beside another app", 260.0, 500.0, false),
        ("a pinch rounds the width", 260.4, 500.0, false),
        ("the keyboard there", 260.0, 240.0, true),
    ] {
        assert_eq!(room.covered(width, height), covered, "{what}");
    }
}
