use super::*;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use be_type_infinite_canvas::CanvasColor;

/// With no frame a preview, and the size a canvas is embedded at, cover what its shapes draw: a
/// thick stroke runs half outside its shape's box.
#[test]
fn a_preview_with_no_frame_shows_the_whole_of_a_thick_outline() {
    let mut ellipse = shaped(Uuid::from_u128(1), CanvasShape::Ellipse);
    ellipse.set_transform(CanvasTransform::new(
        CanvasPoint::new(40.0, -20.0),
        CanvasPoint::new(240.0, 120.0),
        0.0,
    ));
    ellipse.style.stroke_width = 32.0;
    ellipse.style.stroke_color = CanvasColor::Rgba {
        red: 180,
        green: 90,
        blue: 40,
        alpha: 255,
    };
    let editor = open(&Host::default(), Uuid::new_v4());
    let mut preview = BeuiTest::<CanvasRoot>::preview(editor).with_size(Vec2::new(272.0, 152.0));
    preview.hold(None, CanvasContent::new(&Canvas::with_entities([ellipse])));
    preview.run();

    assert_eq!(preview.intrinsic_size(), Some(Vec2::new(272.0, 152.0)));
    preview.snapshot("a_preview_with_no_frame_shows_the_whole_of_a_thick_outline");
}
