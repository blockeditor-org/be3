use super::*;
use be_sdk::driver::{Damage, Surface};
use beui_core::frame_output::Moved;
use beui_types::geometry::Region;
use beui_types::{Color32, Rect, vec2};

fn rows(offset: f32) -> beui_core::frame_output::WindowOutput {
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
/// paints the move again where it landed. A target shorter than the scroll copies what stays in it
/// and paints what comes in from past its edge, and a scroll under an overlay, where the view is
/// erased, is painted again rather than copied.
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

    let moved = Damage::Moved {
        region: strip,
        from,
        by: vec2(0.0, -10.0),
    };
    let (region, shift) = surface::planned(moved, (40, 60), 1.0)
        .expect("a view 60 pixels tall copies the rows that stay in it");
    assert_eq!(
        region,
        Some(Rect::from_min_max(pos2(0.0, 50.0), pos2(40.0, 60.0)).into()),
        "and paints those that were past its edge"
    );
    assert_eq!(
        shift,
        Some(Moved {
            from,
            by: vec2(0.0, -10.0),
        })
    );
    let below = Rect::from_min_max(pos2(0.0, 90.0), pos2(40.0, 120.0));
    let past = Damage::Moved {
        region: strip,
        from: below,
        by: vec2(0.0, -10.0),
    };
    assert_eq!(
        surface::planned(past, (40, 60), 1.0),
        None,
        "a scroll wholly past the view's edge leaves it as it is"
    );

    surface::note(&mut surface, &scrolled, vec2(0.0, 0.0), &[]);
    assert_eq!(
        surface.pending(),
        Some(Damage::Region(
            strip.union(from.translate(vec2(0.0, -10.0)).into())
        )),
        "two moves before a paint are painted again where they landed"
    );

    let mut overlaid = Surface::<surface::Painter>::default();
    let overlay = [Rect::from_min_size(pos2(0.0, 30.0), vec2(20.0, 10.0))];
    surface::note(&mut overlaid, &rows(0.0), vec2(0.0, 0.0), &overlay);
    overlaid.settle();
    surface::note(&mut overlaid, &scrolled, vec2(0.0, 0.0), &overlay);
    assert_eq!(
        overlaid.pending(),
        Some(Damage::Region(
            strip.union(from.translate(vec2(0.0, -10.0)).into())
        )),
        "a scroll under an overlay is painted again where it landed"
    );
}
