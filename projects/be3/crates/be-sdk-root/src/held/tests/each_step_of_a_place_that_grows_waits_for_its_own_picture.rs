use super::*;

/// A sheet that grows by a point a frame, less than a picture may be off, shows each picture where
/// that was asked for.
#[test]
fn each_step_of_a_place_that_grows_waits_for_its_own_picture() {
    let at = Duration::from_millis;
    let tall = |height: u64| vec2(300.0, height as f32);
    let mut places = Places::default();
    for frame in 0..8 {
        places.place(frame, tall(100 + frame), 1.0, at(frame));
        let drawn = frame.saturating_sub(2);
        let shown = places.shown(tall(100 + drawn), 1.0, at(frame));
        assert_eq!(shown, Some(&drawn));
    }
}
