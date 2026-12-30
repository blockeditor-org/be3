use super::*;

/// Placed with an intrinsic size, a preview is laid out at that: a zoom of its placer gives it more
/// pixels, and never more room.
#[test]
fn a_preview_is_laid_out_at_its_intrinsic_size_whatever_the_zoom() {
    let screen = |zoom: f32| {
        let mut place = placed(
            rect((0.0, 0.0), (300.0 * zoom, 200.0 * zoom)),
            ChildMode::Preview,
        );
        place.intrinsic = Some(be_lib_geometry::vec2(300.0, 200.0));
        preview_screen(&place, EditorInstanceId(3), 2.0).metrics
    };
    for (zoom, pixels) in [(0.5, (300, 200)), (1.0, (600, 400)), (4.0, (2048, 1366))] {
        let metrics = screen(zoom);
        assert_eq!((metrics.logical.x, metrics.logical.y), (300.0, 200.0));
        assert_eq!((metrics.pixel_width, metrics.pixel_height), pixels);
    }

    // Without one it is as large as its place, and a page in small in one smaller than a page.
    let screen = |size: (f32, f32)| {
        let place = placed(rect((0.0, 0.0), size), ChildMode::Preview);
        let metrics = preview_screen(&place, EditorInstanceId(3), 2.0).metrics;
        let points = (metrics.logical.x, metrics.logical.y);
        (points, (metrics.pixel_width, metrics.pixel_height))
    };
    assert_eq!(screen((400.0, 300.0)), ((400.0, 300.0), (800, 600)));
    assert_eq!(screen((64.0, 32.0)), ((320.0, 160.0), (128, 64)));
}
