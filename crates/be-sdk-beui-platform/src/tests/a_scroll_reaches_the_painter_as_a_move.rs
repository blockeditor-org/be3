use super::*;
use be_sdk::driver::{Damage, Surface};
use beui_core::context::Moved;
use beui_types::geometry::Region;
use beui_types::{Color32, Rect, vec2};

fn rows(offset: f32) -> beui_core::context::WindowOutput {
    let context = beui_host::native::context();
    let mut output = context
        .run(|context| {
            let painter = context.painter();
            for row in 0..8 {
                painter.rect_filled(
                    Rect::from_min_size(pos2(0.0, row as f32 * 10.0 + offset), vec2(40.0, 10.0)),
                    0.0,
                    Color32::from_gray((row * 30) as u8),
                );
            }
        })
        .main()
        .clone();
    output.changed = true;
    output
}

/// A frame whose scroll the window copies hands the view's surface that move, to copy on the
/// texture before it paints the strip the scroll exposed; a second frame before it is painted
/// paints the move again where it landed.
#[test]
fn a_scroll_reaches_the_painter_as_a_move() {
    let mut surface = Surface::<surface::Painter>::default();
    surface::note(&mut surface, &rows(0.0), vec2(0.0, 0.0), &[]);
    surface.settle();

    let from = Rect::from_min_max(pos2(0.0, 10.0), pos2(40.0, 80.0));
    let strip = Region::from(Rect::from_min_max(pos2(0.0, 70.0), pos2(40.0, 80.0)));
    let mut scrolled = rows(-10.0);
    scrolled.moved = Some(Moved {
        from,
        by: vec2(0.0, -10.0),
    });
    scrolled.damage = strip;
    surface::note(&mut surface, &scrolled, vec2(0.0, 0.0), &[]);
    assert_eq!(
        surface.pending(),
        Some(Damage::Moved {
            region: strip,
            from,
            by: vec2(0.0, -10.0),
        })
    );

    surface::note(&mut surface, &scrolled, vec2(0.0, 0.0), &[]);
    assert_eq!(
        surface.pending(),
        Some(Damage::Region(
            strip.union(from.translate(vec2(0.0, -10.0)).into())
        )),
        "two moves before a paint are painted again where they landed"
    );
}
