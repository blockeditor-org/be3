use super::*;
use beui_view::reactive::{Draw, Painter};

/// Over a page another surface shows, a sheet of glass is cut out of the scrim that dims what it lies over, which is filled around it:
/// the pixels are those of a layer that erases it, which another fill beneath asks for. So is a
/// bar out of the fade under it.
#[test]
fn a_punch_in_a_scrim_alone_takes_no_layer() {
    let scrim = Color32::from_rgba_unmultiplied(10, 20, 30, 150);
    let holes = [
        (Rect::from_min_max(pos2(4.0, 30.0), pos2(60.0, 90.0)), 11.3),
        (Rect::from_min_max(pos2(6.0, 4.0), pos2(58.0, 20.0)), 1.0e4),
    ];
    let shown = |fade: f32, twice: bool| {
        let draw: Draw = Rc::new(move |painter: &Painter, rect: Rect| {
            painter.rect_filled(rect, 0.0, scrim);
            if twice {
                painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 1));
            }
        });
        let mut document = build(move || {
            view! {
                <Root clear_color={Color32::TRANSPARENT}>
                    <Frame fade_edges={Sides::ZERO.bottom(fade)}>
                        <Drawing draw={draw.clone()} />
                    </Frame>
                </Root>
            }
        });
        let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
        let mut target = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
        let taken = layers(|| {
            target.draw_in(
                &context,
                Color32::TRANSPARENT,
                |_| Repaint::Everything,
                |painter| {
                    painter.rect_filled(everything(), 0.0, Color32::WHITE);
                    painter.punch(everything(), 0.0);
                    document.show(painter.ctx(), everything());
                    for (hole, radius) in holes {
                        painter.punch(hole, radius);
                        painter.punch(hole, radius);
                    }
                },
            );
        });
        (target.read(), taken)
    };
    for fade in [0.0, 40.0] {
        let (cut, none) = shown(fade, false);
        let (erased, some) = shown(fade, true);
        assert_eq!(none, 0);
        assert!(some > 0);
        for (x, y) in (0..SIZE).flat_map(|y| (0..SIZE).map(move |x| (x, y))) {
            let (cut, erased) = (cut.pixel(x, y), erased.pixel(x, y));
            let off = cut
                .iter()
                .zip(erased)
                .map(|(cut, erased)| cut.abs_diff(erased));
            assert!(
                off.max() <= Some(3),
                "at ({x}, {y}), faded over {fade}: {cut:?} and {erased:?}"
            );
        }
        assert_eq!(cut.pixel(30, 50), [0; 4]);
        assert!(cut.pixel(30, 25)[3] > 60, "the scrim shows beside them");
    }
}
