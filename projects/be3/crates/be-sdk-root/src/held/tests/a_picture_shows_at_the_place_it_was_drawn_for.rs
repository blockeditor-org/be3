use super::*;

#[test]
fn a_picture_shows_at_the_place_it_was_drawn_for() {
    let at = Duration::from_millis;
    let (small, large, larger) = (vec2(100.0, 50.0), vec2(300.0, 200.0), vec2(300.0, 240.0));
    let mut places = Places::default();
    assert_eq!(places.shown(small, 2.0, at(0)), None);
    places.place("card", small, 1.0, at(0));
    assert_eq!(places.shown(small, 2.0, at(0)), Some(&"card"));

    // One only moved goes there with the picture it has.
    places.place("card scrolled", small, 1.0, at(10));
    assert_eq!(places.shown(small, 2.0, at(10)), Some(&"card scrolled"));

    // Resized again before it was drawn, each picture shows where it was asked for.
    places.place("sheet", large, 1.0, at(20));
    places.place("taller sheet", larger, 1.0, at(36));
    assert_eq!(places.shown(small, 2.0, at(40)), Some(&"card scrolled"));
    assert_eq!(places.shown(large, 2.0, at(52)), Some(&"sheet"));
    assert_eq!(places.shown(larger, 2.0, at(68)), Some(&"taller sheet"));

    // Not for ever, and one of no size asked for shows at the latest place.
    let ends = at(20) + LATE_PICTURE;
    assert_eq!(places.shown(small, 2.0, ends), Some(&"taller sheet"));
    assert_eq!(
        places.shown(vec2(7.0, 7.0), 2.0, at(40)),
        Some(&"taller sheet")
    );
}
