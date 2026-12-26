use super::*;

#[test]
fn a_faded_slab_lets_what_it_lies_on_through() {
    let faded = GlassSlab {
        opacity: 0.5,
        ..slab(vec![pane(40.0, 40.0, 160.0, 100.0, plate())])
    };
    let pixels = bench().drawn(|_, _| [0, 0, 0, 255], &[faded]);
    assert_eq!(at(&pixels, 120, 90), [15, 30, 45, 255]);
}
