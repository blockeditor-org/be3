use super::*;

#[test]
fn a_frame_paints_its_outline_over_its_fill() {
    beui_core::paint_tools::install_paint_tools(Some(std::rc::Rc::new(
        beui_devtools::PaintVerifier::new(),
    )));
    let interior = Color32::from_rgb(80, 80, 80);
    let mut document = Document::new();
    let frame = document.create_frame();
    document.set_frame_style(
        frame,
        beui_core::base::frame::FrameStyle {
            fill: interior.into(),
            outline: Some(beui_types::layout::Outline::new(Color32::WHITE, 1.0)),
            ..Default::default()
        },
    );
    document.set_root(frame.id());

    let capture = capture(Color32::BLACK, |painter| {
        document.show(
            painter.ctx(),
            Rect::from_min_max(pos2(16.0, 16.0), pos2(48.0, 48.0)),
        );
    });

    assert_eq!(capture.pixel(16, 32), [255, 255, 255, 255]);
    assert_eq!(capture.pixel(32, 16), [255, 255, 255, 255]);
    assert_eq!(capture.pixel(47, 32), [255, 255, 255, 255]);
    assert_eq!(capture.pixel(32, 47), [255, 255, 255, 255]);
    assert_eq!(capture.pixel(32, 32), [80, 80, 80, 255]);
}
