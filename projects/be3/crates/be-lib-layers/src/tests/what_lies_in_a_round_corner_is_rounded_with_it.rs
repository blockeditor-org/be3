use super::*;

#[test]
fn what_lies_in_a_round_corner_is_rounded_with_it() {
    let window = Layer {
        corner_radii: [0.0, 0.0, 8.0, 8.0],
        ..layer(1, Pos2::ZERO, (100, 100))
    };
    // Two of their pixels are a point.
    let mut left = layer(2, pos2(0.0, 30.0), (50, 40));
    left.round_within(&window);
    assert_eq!(left.radii(), [0.0, 0.0, 0.0, 8.0]);
    let mut clear = layer(3, pos2(10.0, 10.0), (60, 60));
    clear.round_within(&window);
    assert_eq!(clear.radii(), [0.0; 4]);
}
