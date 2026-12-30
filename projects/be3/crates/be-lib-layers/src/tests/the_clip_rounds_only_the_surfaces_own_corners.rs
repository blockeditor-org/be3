use super::*;

#[test]
fn the_clip_rounds_only_the_surfaces_own_corners() {
    let mut cut = Layer {
        corner_radii: [1.0, 2.0, 3.0, 4.0],
        ..layer(1, Pos2::ZERO, (100, 100))
    };
    assert_eq!(cut.radii(), [1.0, 2.0, 3.0, 4.0]);
    cut.clip = rect(0.0, 0.0, 99.9999, 100.0);
    assert_eq!(cut.radii(), [1.0, 2.0, 3.0, 4.0]);
    cut.clip = rect(0.0, 0.0, 100.0, 60.0);
    assert_eq!(cut.radii(), [1.0, 2.0, 0.0, 0.0]);
}
