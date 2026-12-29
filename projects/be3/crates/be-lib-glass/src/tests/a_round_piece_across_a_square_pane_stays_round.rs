use super::*;

#[test]
fn a_round_piece_across_a_square_pane_stays_round() {
    let pane = |rect: Rect, radius: f32| EffectPane {
        rect,
        radii: [radius; 4],
        fill: Default::default(),
        params: GlassLook::CLEAR.params(),
    };
    let square = pane(
        Rect::from_min_size(pos2(20.0, 20.0), vec2(160.0, 48.0)),
        0.0,
    );
    let round = pane(
        Rect::from_min_size(pos2(60.0, 20.0), vec2(60.0, 48.0)),
        24.0,
    );
    let glass = super::panes([square, round.clone()].into_iter());
    let piece = glass.iter().find(|piece| piece.rect == round.rect);
    assert_eq!(piece.expect("it is there").radii, [24.0; 4]);
}
