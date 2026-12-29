use super::*;

/// What lies in a pane from side to side cuts it, half a point apart, and has the pane's corners
/// where it is at its end. What only lies on it doesn't, and a cut of its own leaves nothing there. One
/// that fills it stands in its place.
#[test]
fn a_pane_is_cut_by_the_pieces_that_lie_across_it() {
    let cut = GlassLook {
        cut: true,
        ..GlassLook::CLEAR
    };
    let of =
        |x: f32, y: f32, width: f32, height: f32, radii: [f32; 4], look: GlassLook| EffectPane {
            rect: Rect::from_min_size(pos2(x, y), vec2(width, height)),
            radii,
            fill: Default::default(),
            params: look.params().into(),
        };
    let cuts = panes(
        [
            of(0.0, 0.0, 200.0, 40.0, [20.0; 4], frosted()),
            of(160.0, 0.0, 40.0, 40.0, [0.0; 4], hoary()),
            of(60.0, 0.0, 1.0, 40.0, [0.0; 4], cut),
            of(90.0, 10.0, 20.0, 20.0, [4.0; 4], hoary()),
        ]
        .into_iter(),
    );
    let mut cuts: Vec<_> = (cuts.iter())
        .map(|pane| (pane.rect.min.x, pane.rect.max.x, pane.radii))
        .collect();
    cuts.sort_by(|one, other| one.0.total_cmp(&other.0));
    assert_eq!(
        cuts,
        [
            (0.0, 60.25, [20.0, 0.0, 0.0, 20.0]),
            (60.75, 159.5, [0.0; 4]),
            (90.0, 110.0, [4.0; 4]),
            (160.0, 200.0, [0.0, 20.0, 20.0, 0.0]),
        ]
    );

    let filled = panes(
        [
            of(0.0, 0.0, 40.0, 40.0, [20.0; 4], frosted()),
            of(0.0, 0.05, 40.0, 39.95, [0.0; 4], hoary()),
        ]
        .into_iter(),
    );
    let [pane] = filled.as_slice() else {
        panic!("the later one alone is left: {filled:?}");
    };
    assert_eq!((pane.look, pane.radii), (hoary(), [20.0; 4]));
}
