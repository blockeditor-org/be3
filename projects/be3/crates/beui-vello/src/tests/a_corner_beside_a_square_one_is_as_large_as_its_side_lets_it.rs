use super::*;

/// The end of a bar with round ends is narrower than the bar is high, and is still the bar's curve.
#[test]
fn a_corner_beside_a_square_one_is_as_large_as_its_side_lets_it() {
    let radii = |width: f64, height: f64, radii: [f32; 4]| {
        fitted(Rect::new(0.0, 0.0, width, height), radii).map(f64::round)
    };
    let full = 10_000.0;
    assert_eq!(radii(42.0, 56.0, [full, 0.0, 0.0, full]), [28.0, 0.0, 0.0, 28.0]);
    assert_eq!(radii(20.0, 56.0, [full, 0.0, 0.0, full]), [20.0, 0.0, 0.0, 20.0]);
    assert_eq!(radii(200.0, 56.0, [full; 4]), [28.0; 4]);
    assert_eq!(radii(40.0, 10.0, [7.0, 7.0, 0.0, 0.0]), [7.0, 7.0, 0.0, 0.0]);
}
