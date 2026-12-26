use super::*;

#[test]
fn clear_glass_shows_what_is_behind_it() {
    let pixels = bench().drawn(
        halves,
        &[slab(vec![pane(40.0, 40.0, 176.0, 100.0, GlassLook::CLEAR)])],
    );
    assert!(at(&pixels, 80, 90)[1] > 180, "{:?}", at(&pixels, 80, 90));
    assert!(at(&pixels, 180, 90)[1] < 90, "{:?}", at(&pixels, 180, 90));
}
