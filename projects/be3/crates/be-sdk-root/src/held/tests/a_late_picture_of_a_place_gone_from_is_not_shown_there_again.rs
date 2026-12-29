use super::*;

/// A canvas in a note takes the window and gives it back before it drew that: its picture is its
/// card's still, so it stays there, and the window's, coming late, shows it nowhere else.
#[test]
fn a_late_picture_of_a_place_gone_from_is_not_shown_there_again() {
    let at = Duration::from_millis;
    let (card, window) = (vec2(100.0, 50.0), vec2(300.0, 200.0));
    let mut places = Places::default();
    places.place("card", card, 1.0, at(0));
    places.place("window", window, 1.0, at(10));
    assert_eq!(places.shown(card, 1.0, at(12)), Some(&"card"));
    assert_eq!(next(), Some(at(10) + LATE_PICTURE));

    places.place("card again", card, 1.0, at(20));
    assert_eq!(places.shown(card, 1.0, at(22)), Some(&"card again"));
    assert_eq!(next(), None, "nothing is waited for");
    assert_eq!(places.shown(window, 1.0, at(30)), Some(&"card again"));
    assert_eq!(places.shown(card, 1.0, at(40)), Some(&"card again"));

    // One let go of asks for no frame.
    places.place("window again", window, 1.0, at(50));
    places.shown(card, 1.0, at(50));
    assert!(next().is_some());
    drop(places);
    assert_eq!(next(), None);
}
