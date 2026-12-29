use be_lib_geometry::{Rect, pos2};

use super::*;

/// A rect moved has a size a hair off the one it had, which asks its app for the same pixels.
#[test]
fn a_place_moved_by_parts_of_a_pixel_goes_there_at_once() {
    let at = Duration::from_millis;
    let picture = vec2(201.0, 101.0);
    let mut places = Places::default();
    let mut sizes = Vec::new();
    for step in 0..100_u64 {
        let corner = pos2(10.0, 20.0) + vec2(0.1, 0.1) * step as f32;
        let rect = Rect::from_min_max(corner, corner + vec2(200.3, 100.3));
        sizes.push(rect.size());
        places.place(step, rect.size(), 1.0, at(step));
        assert_eq!(places.shown(picture, 1.0, at(step)), Some(&step));
        assert_eq!(next(), None, "nothing is waited for");
    }
    assert!(sizes.iter().any(|size| *size != sizes[0]));

    // So does one that shrinks by less than a pixel.
    places.place(100, vec2(200.1, 100.1), 1.0, at(100));
    assert_eq!(places.shown(picture, 1.0, at(100)), Some(&100));
    assert_eq!(next(), None);
}
