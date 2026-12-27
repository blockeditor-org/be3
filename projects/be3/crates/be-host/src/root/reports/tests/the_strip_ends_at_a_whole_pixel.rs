use super::*;

/// What shows under it would be blurred otherwise: 20 points are 52.5 pixels of a phone's.
#[test]
fn the_strip_ends_at_a_whole_pixel() {
    for scale in [1.0, 1.25, 1.5, 2.0, 2.625, 3.0] {
        for clear in [0.0, 24.0, 48.4] {
            let ends = strip(clear, scale);
            let pixels = ends * scale;
            assert!((pixels - pixels.round()).abs() < 1e-3, "{clear} at {scale}");
            assert!((ends - clear - STRIP).abs() <= 0.5 / scale + 1e-3);
        }
    }
}
