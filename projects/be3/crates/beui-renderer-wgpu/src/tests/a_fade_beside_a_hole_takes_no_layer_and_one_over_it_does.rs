use super::*;
use beui_view::primitives::*;
use beui_view::reactive::{Draw, Painter, view};
use std::rc::Rc;

/// What is beneath a fade beside a hole is one colour. Over a hole cut already nothing is: what
/// the fade holds shows there as far as the ramp lets it through, and not the colour beside it.
#[test]
fn a_fade_beside_a_hole_takes_no_layer_and_one_over_it_does() {
    let shown = |hole: Rect| {
        let ground = Color32::from_rgb(20, 40, 90);
        let draw: Draw = Rc::new(|painter: &Painter, rect: Rect| {
            painter.rect_filled(rect, 0.0, Color32::WHITE);
            painter.rect_filled(rect, 0.0, Color32::WHITE);
        });
        let mut document = build(move || {
            view! {
                <Root clear_color={Color32::TRANSPARENT}>
                    <Frame padding={Sides::new(4.0, 6.0, 4.0, 40.0)}>
                        <Frame fade_edges={Sides::new(0.0, 10.0, 0.0, 0.0)}>
                            <Drawing draw={draw.clone()} />
                        </Frame>
                    </Frame>
                </Root>
            }
        });
        let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
        let mut target = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
        let layers = layers(|| {
            target.draw_in(
                &context,
                Color32::TRANSPARENT,
                |_| Repaint::Everything,
                |painter| {
                    painter.rect_filled(everything(), 0.0, ground);
                    painter.punch(hole, 0.0);
                    document.show(painter.ctx(), everything());
                },
            );
        });
        (target.read(), layers)
    };
    let (beside, none) = shown(Rect::from_min_max(pos2(8.0, 40.0), pos2(30.0, 60.0)));
    assert_eq!(none, 0);
    let (over, some) = shown(Rect::from_min_max(pos2(8.0, 2.0), pos2(30.0, 30.0)));
    assert!(some > 0);
    let [red, green, blue, alpha] = over.pixel(16, 8);
    assert!(
        red == green && green == blue && blue == alpha,
        "white alone"
    );
    assert!((30..100).contains(&alpha), "as the ramp lets it: {alpha}");
    assert_eq!(over.pixel(16, 3), [0; 4], "the hole above it");
    assert_eq!(beside.pixel(16, 50), [0; 4], "the hole beneath it");
    let (one, other) = (beside.pixel(44, 8), over.pixel(44, 8));
    let off = one
        .iter()
        .zip(other)
        .map(|(one, other)| one.abs_diff(other));
    assert!(off.max() <= Some(1), "{one:?} and {other:?}, off the hole");
}
