use super::*;

#[test]
fn a_rect_covers_the_whole_pixels_it_reaches_into() {
    let grid = PixelGrid::new(2.0);
    let rect = Rect::from_min_max(pos2(0.6, 1.0), pos2(2.6, 3.0));
    let covered = Rect::from_min_max(pos2(0.5, 1.0), pos2(3.0, 3.0));
    assert_eq!(grid.cover(rect), covered);
    assert_eq!(grid.cover(covered), covered);
}
