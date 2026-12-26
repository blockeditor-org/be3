use super::*;

/// A preview drawn as its thumbnail is asked for its preview view at `THUMBNAIL_PIXELS` along
/// its longer side, never one more, which the host refuses to keep: a place whose raster rounds
/// up past it (1.21 by 1, among many) is held to it.
#[test]
fn a_thumbnail_is_asked_for_at_most_its_pixels_along_a_side() {
    let most = thumbnails::THUMBNAIL_PIXELS as u32;
    let screen = |width: f32, height: f32| {
        let screen = thumbnails::screen(
            &placed(rect((0.0, 0.0), (width, height)), ChildMode::Preview),
            EditorInstanceId(3),
        );
        (screen.metrics.pixel_width, screen.metrics.pixel_height)
    };
    assert_eq!(screen(1.21, 1.0).0, most);
    for hundredths in 100..2000 {
        let side = hundredths as f32 / 100.0;
        for (width, height) in [(side, 1.0), (1.0, side), (side * 7.3, side)] {
            let (pixel_width, pixel_height) = screen(width, height);
            assert_eq!(
                pixel_width.max(pixel_height),
                most,
                "{width} by {height} is asked at {pixel_width} by {pixel_height}"
            );
        }
    }
}
