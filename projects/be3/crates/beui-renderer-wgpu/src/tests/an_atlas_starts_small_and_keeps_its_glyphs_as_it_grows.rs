use super::*;

#[test]
fn an_atlas_starts_small_and_keeps_its_glyphs_as_it_grows() {
    let text = |painter: &beui_core::painter::Painter| {
        painter.text(
            pos2(4.0, 4.0),
            "beui",
            FontId::proportional(24.0),
            Color32::WHITE,
        );
    };
    let expected = capture(Color32::BLACK, text);
    let mut target = Target::new();
    let resources = target.renderer.resources().clone();
    let height = || resources.0.borrow().atlas.view.texture().height();
    target.draw(Color32::BLACK, Repaint::Everything, text);
    assert_eq!(height(), crate::ATLAS_START);

    target.draw(Color32::BLACK, Repaint::Everything, |painter| {
        painter.text(
            pos2(0.0, 0.0),
            "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
            FontId::proportional(200.0),
            Color32::WHITE,
        );
    });
    assert!(height() > crate::ATLAS_START);

    target.draw(Color32::BLACK, Repaint::Everything, text);
    assert_eq!(
        target.read().pixels,
        expected.pixels,
        "glyphs placed before the atlas grew are where they were"
    );
}
