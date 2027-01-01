use super::*;

/// A bar docked along the foot leaves a sheet's bounds short of the gesture bar there, which says
/// nothing of the cutout at a side they do reach.
#[test]
fn what_covers_a_screens_edge_counts_only_beside_bounds_that_reach_it() {
    let screen = Rect::from_min_max(Pos2::new(100.0, 0.0), Pos2::new(900.0, 600.0));
    let covered = Insets {
        left: 30.0,
        top: 24.0,
        right: 0.0,
        bottom: 20.0,
        keyboard: 0.0,
    };
    let clear = covered.inside(screen);
    assert_eq!(Insets::beside(screen, clear, clear), covered);

    // Worked out another way, so off by a rounding.
    let above_a_bar = Rect::from_min_max(
        Pos2::new(clear.min.x + 0.01, clear.min.y),
        Pos2::new(clear.max.x, clear.max.y - 48.0),
    );
    assert_eq!(
        Insets::beside(screen, clear, above_a_bar),
        Insets {
            bottom: 0.0,
            ..covered
        }
    );
}
