use super::*;
use crate::driver::surface::Surface;

/// A scroll's move reaches the painter only for a buffer that holds the frame before, the one
/// a copy is right on; an older buffer, or a move meeting other damage, paints again where it
/// landed instead.
#[test]
fn a_move_is_copied_only_on_the_buffer_holding_the_frame_before() {
    let strip = Region::from(Rect::from_min_size(Pos2::new(0.0, 20.0), vec2(40.0, 10.0)));
    let from = Rect::from_min_size(Pos2::new(0.0, 10.0), vec2(40.0, 20.0));
    let moved = Damage::Moved {
        region: strip,
        from,
        by: vec2(0.0, -10.0),
    };
    let landed = strip.union(from.translate(vec2(0.0, -10.0)).into());

    let mut surface = Surface::<()>::default();
    surface.painted(1, Some(Damage::Region(strip)));
    assert_eq!(surface.repaint(Some(moved)), Some(moved));

    surface.painted(2, Some(Damage::Region(strip)));
    assert_eq!(
        surface.repaint(Some(moved)),
        Some(Damage::Region(landed)),
        "a buffer two frames old missed a frame the copy would carry"
    );

    // An older buffer missed a move too: it paints where that move landed.
    let mut surface = Surface::<()>::default();
    surface.painted(2, Some(moved));
    assert_eq!(surface.repaint(None), Some(Damage::Region(landed)));

    // Two frames' damage before a paint: no one copy carries both.
    assert_eq!(
        moved.union(Some(Damage::Region(strip))),
        Damage::Region(landed)
    );
    assert_eq!(Damage::Everything.union(Some(moved)), Damage::Everything);
}
