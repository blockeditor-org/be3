use super::*;

/// A few bytes can ask for a grid of any size: one past the limit is refused, alike on every
/// replica, whether it has cells or only rows.
#[test]
fn a_grid_is_never_reshaped_past_what_a_document_may_hold() {
    let held = Bounds::new(0, 0, 2, 2);
    let mut document = painted(&picture(held), &[(1, 1, 5)]);
    let before = document.clone();
    for bounds in [
        Bounds::new(0, 0, u32::MAX, u32::MAX),
        Bounds::new(0, 0, 0, u32::MAX),
        Bounds::new(0, 0, u32::MAX, 0),
        Bounds::new(0, 0, 1 << 16, 1 << 16),
        // A cell in each tile.
        Bounds::new(0, 0, 1, 1 << 24),
        Bounds::new(i32::MIN, i32::MIN, (1 << 26) + 1, 1),
    ] {
        let change = Picture::PIXELS.reshape(ObjectId::ROOT, bounds);
        assert!(document.step(&change.clone().into()).is_none());
        document.apply(&change.into());
        assert_eq!(document, before, "{bounds:?}");
    }
    assert!(!Bounds::new(0, 0, 1, 1).fits(17), "a cell of 17 bytes");
    // Its tiles begin elsewhere than it does.
    assert!(Bounds::new(-1, -1, 4096, 4096).fits(4));
    let wide = Bounds::new(0, 0, 4096, 2);
    document.apply(&Picture::PIXELS.reshape(ObjectId::ROOT, wide).into());
    assert_eq!(document.root().pixels.bounds(), wide);
    assert_eq!(pixel(&document, 1, 1), Some(5));
}
