use super::*;
use beui_types::geometry::Region;

/// The edges of two outlines that cross, as damage where one takes over from the other, with a hole
/// over some of them: what is drawn in them is clipped to no path, and shows as in a whole repaint.
#[test]
fn an_outline_that_gives_way_to_another_across_a_hole_clips_to_no_path() {
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    let ground = Color32::from_rgb(20, 40, 90);
    let paint = |painter: &Painter| {
        painter.rect_filled(everything(), 0.0, ground);
        let white = Color32::from_rgba_unmultiplied(255, 255, 255, 120);
        disc(painter, pos2(32.0, 32.0), 31.3, white);
        painter.punch(Rect::from_min_max(pos2(14.0, 30.0), pos2(30.0, 44.0)), 0.0);
    };
    let edges = |outer: Rect| {
        let inner = outer.shrink(2.0);
        [
            Rect::from_min_max(outer.min, pos2(outer.right(), inner.top())),
            Rect::from_min_max(pos2(outer.left(), inner.bottom()), outer.max),
            Rect::from_min_max(
                pos2(outer.left(), inner.top()),
                pos2(inner.left(), inner.bottom()),
            ),
            Rect::from_min_max(
                pos2(inner.right(), inner.top()),
                pos2(outer.right(), inner.bottom()),
            ),
        ]
    };
    let outlines = [
        Rect::from_min_max(pos2(4.0, 4.0), pos2(40.0, 40.0)),
        Rect::from_min_max(pos2(20.0, 20.0), pos2(60.0, 60.0)),
    ];
    let mut region = Region::NOTHING;
    for edge in outlines.into_iter().flat_map(edges) {
        region.add(edge);
    }
    assert_eq!(region.rects().len(), Region::MOST, "{region:?}");

    let mut target = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
    let draw = |target: &mut Target, repaint: Repaint| {
        path_clips(|| {
            target.draw_in(&context, Color32::TRANSPARENT, |_| repaint, paint);
        })
    };
    draw(&mut target, Repaint::Everything);
    let whole = target.read();
    let background = Color32::TRANSPARENT;
    let clips = draw(&mut target, Repaint::Region { region, background });
    assert_eq!(clips, 0);
    assert!(target.read().pixels == whole.pixels);
}
