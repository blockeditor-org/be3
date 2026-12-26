use super::*;
use beui_core::filter::Filter;
use beui_view::primitives::*;

/// A hole clears what a drawing, a group with one and a filter painted before it, as it clears
/// the shapes before it, and leaves what they paint after it, whatever its shape. A square one takes
/// no layer in any order.
#[test]
fn a_hole_clears_what_was_drawn_before_it_and_nothing_after() {
    let drawn = Rect::from_min_max(pos2(24.0, 24.0), pos2(40.0, 40.0));
    let ground = Color32::from_rgb(20, 40, 90);
    let square = Rect::from_min_max(pos2(16.0, 12.0), pos2(48.0, 40.0));
    let pivot = square.center();
    for (shape, radius, turn) in [
        ("square", 0.0, 0.0_f32),
        ("rounded", 6.0, 0.0),
        ("turned", 3.0, 0.1),
    ] {
        for (other, over) in [
            ("drawing", [0, 255, 0, 255]),
            ("group", [0, 128, 0, 128]),
            // Blurred with what is around the hole.
            ("filter", [0; 4]),
        ] {
            for hole_last in [true, false] {
                let drawing = beui_draw::drawing(Green::default());
                let mut document = build({
                    let drawing = drawing.clone();
                    move || {
                        let drawing = drawing.clone();
                        view! {
                            <Root clear_color={Color32::TRANSPARENT}>
                                <Frame padding={Sides::all(24.0)}>
                                    <Frame opacity=0.5>
                                        <Drawing draw={Prop::Static(draw_gpu(Some(drawing)))} />
                                    </Frame>
                                </Frame>
                            </Root>
                        }
                    }
                });
                let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
                let mut target = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
                let punch = |painter: &Painter| {
                    painter.rotated(pivot, turn).punch(square, radius);
                };
                let layers = layers(|| {
                    target.draw_in(
                        &context,
                        Color32::TRANSPARENT,
                        |_| Repaint::Everything,
                        |painter| {
                            painter.rect_filled(everything(), 0.0, ground);
                            if !hole_last {
                                punch(painter);
                            }
                            match other {
                                "drawing" => painter.drawing(drawn, &drawing),
                                "group" => {
                                    document.show(painter.ctx(), everything());
                                }
                                _ => painter.ctx().apply_filter(Filter {
                                    region: Rect::from_min_max(pos2(0.0, 44.0), pos2(64.0, 64.0)),
                                    blur: 2.0,
                                    ..Filter::default()
                                }),
                            }
                            if hole_last {
                                punch(painter);
                            }
                            painter.rect_filled(
                                Rect::from_min_max(pos2(44.0, 12.0), pos2(56.0, 16.0)),
                                0.0,
                                Color32::WHITE,
                            );
                        },
                    );
                });
                let shown = target.read();
                let case = format!("{shape}, {other}, the hole last: {hole_last}");
                let over = if hole_last { [0; 4] } else { over };
                assert_eq!(shown.pixel(20, 16), [0; 4], "the hole: {case}");
                assert_eq!(shown.pixel(32, 32), over, "where both are: {case}");
                assert_eq!(shown.pixel(8, 16), ground.to_array(), "beside: {case}");
                assert_eq!(shown.pixel(46, 14), [255; 4], "drawn after both: {case}");
                assert_eq!(layers > 0, shape != "square", "{case}");
            }
        }
    }
}
