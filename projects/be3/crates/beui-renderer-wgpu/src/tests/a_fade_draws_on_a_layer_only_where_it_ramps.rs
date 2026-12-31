use super::*;
use beui_view::primitives::*;
use beui_view::reactive::{Draw, Painter, view};
use std::rc::Rc;

/// Over one colour a fade takes no layer. Over anything else only what lies on a ramp is drawn on
/// one, if it is more than one fill, and only for the edges that ramp there: a repaint between the ramps takes none. Each way
/// each pixel lies between what is beneath the fade and what it holds, as far as the ramps there
/// let it through.
#[test]
fn a_fade_draws_on_a_layer_only_where_it_ramps() {
    const BENEATH: Color32 = Color32::from_rgb(20, 40, 90);
    // A rounded frame of the colour beneath isn't told from any other shape there.
    let shown = |fade_edges: Sides, radius: f32| {
        let draw: Draw = Rc::new(move |painter: &Painter, rect: Rect| {
            let at = |x: f32, y: f32| rect.min + vec2(x, y);
            let disc = |center: Pos2, radius: f32, alpha: u8| {
                let bounds = Rect::from_center_size(center, vec2(radius, radius) * 2.0);
                let white = Color32::from_rgba_unmultiplied(255, 255, 255, alpha);
                painter.rect_filled(bounds, radius, white);
            };
            painter.rect_filled(
                Rect::from_min_max(at(4.0, 1.0), at(52.0, 50.0)),
                0.0,
                Color32::from_rgb(200, 90, 10),
            );
            disc(at(26.0, 8.3), 9.0, 120);
            disc(at(26.5, 26.0), 12.0, 200);
            disc(at(10.0, 44.0), 9.0, 90);
        });
        build(move || {
            view! {
                <Root clear_color={BENEATH}>
                    <Frame fill=BENEATH radius padding={Sides::new(4.0, 6.0, 4.0, 6.0)}>
                        <Frame fade_edges>
                            <Drawing draw={draw.clone()} />
                        </Frame>
                    </Frame>
                </Root>
            }
        })
    };
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    let draw = |target: &mut Target, document: &mut Document, repaint: Repaint| {
        layers(|| {
            target.draw_in(
                &context,
                BENEATH,
                |_| repaint,
                |painter| document.show(painter.ctx(), everything()),
            );
        })
    };
    let none = Sides::ZERO;
    let mut target = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
    draw(&mut target, &mut shown(none, 3.0), Repaint::Everything);
    let held = target.read();
    // The layers over the rounded frame that a repaint of all, of the middle and of a place on the lower ramp takes.
    let faded = [
        (none.bottom(9.5), 2, 0, 2),
        (none.top(9.0).bottom(12.0), 4, 0, 2),
        (none.left(6.0).right(6.5), 2, 0, 0),
        (Sides::new(6.0, 9.0, 6.0, 9.0), 10, 0, 2),
        (none.left(30.0).right(30.0), 3, 3, 3),
    ];
    let over = |radius: f32| faded.map(|faded| (radius, faded));
    for (radius, (widths, all, middle, low)) in over(3.0).into_iter().chain(over(0.0)) {
        let mut document = shown(widths, radius);
        let mut target = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
        let part = |top: f32, bottom: f32| Repaint::Region {
            region: Rect::from_min_max(pos2(20.0, top), pos2(40.0, bottom)).into(),
            background: BENEATH,
        };
        for (repaint, takes) in [
            (Repaint::Everything, all),
            (part(24.0, 40.0), middle),
            (part(40.0, 56.0), low),
        ] {
            let layers = draw(&mut target, &mut document, repaint);
            let takes = if radius > 0.0 { takes } else { 0 };
            assert_eq!(layers, takes, "fading {widths:?}");
            let capture = target.read();
            for (x, y) in (0..SIZE).flat_map(|y| (0..SIZE).map(move |x| (x, y))) {
                let ramp = |from: f32, width: f32| match width > 0.0 {
                    true => (from / width).clamp(0.0, 1.0),
                    false => 1.0,
                };
                let (h, v) = (x as f32 + 0.5, y as f32 + 0.5);
                let strength = ramp(h - 4.0, widths.left)
                    * ramp(60.0 - h, widths.right)
                    * ramp(v - 6.0, widths.top)
                    * ramp(58.0 - v, widths.bottom);
                let beneath = BENEATH.to_array();
                let expected: [f32; 3] = std::array::from_fn(|at| {
                    let beneath = f32::from(beneath[at]);
                    beneath + (f32::from(held.pixel(x, y)[at]) - beneath) * strength
                });
                let got = capture.pixel(x, y);
                assert!(
                    expected
                        .iter()
                        .zip(got)
                        .all(|(expected, got)| (expected - f32::from(got)).abs() <= 3.0),
                    "fading {widths:?}: {got:?}, not {expected:?}, at ({x}, {y})"
                );
            }
        }
    }
}
