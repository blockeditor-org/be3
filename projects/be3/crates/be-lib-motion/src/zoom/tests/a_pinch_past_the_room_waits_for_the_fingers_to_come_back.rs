use super::*;

#[test]
fn a_pinch_past_the_room_waits_for_the_fingers_to_come_back() {
    let mut pinch = PinchHold::new(100.0, (0.5, 1.6));
    let mut zoom = 1.0;
    for (apart, shows) in [
        (200.0, 1.6),
        (180.0, 1.6),
        (150.0, 1.5),
        (100.0, 1.0),
        (20.0, 0.5),
    ] {
        zoom *= pinch.moved(apart) * pinch.finish();
        assert!((zoom - shows).abs() < 1e-3, "{apart} apart: {zoom}");
    }
}
