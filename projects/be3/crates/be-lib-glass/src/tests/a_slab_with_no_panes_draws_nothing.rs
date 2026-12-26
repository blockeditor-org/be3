use super::*;

#[test]
fn a_slab_with_no_panes_draws_nothing() {
    let pixels = bench().drawn(halves, &[slab(Vec::new())]);
    assert_eq!(at(&pixels, 120, 90), [255; 4]);
}
