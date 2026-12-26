use super::*;

#[test]
fn frost_softens_an_edge_that_clear_glass_keeps_sharp() {
    let bench = bench();
    let contrast = |look| {
        let pixels = bench.drawn(halves, &[slab(vec![pane(20.0, 40.0, 216.0, 100.0, look)])]);
        (1..SIZE.0)
            .filter(|x| (60..196).contains(x))
            .map(|x| at(&pixels, x, 90)[1].abs_diff(at(&pixels, x - 1, 90)[1]))
            .max()
    };
    let (clear, frosted) = (contrast(GlassLook::CLEAR), contrast(frosted()));
    assert!(clear > Some(60), "{clear:?}");
    assert!(frosted < Some(40), "{frosted:?}");
}
