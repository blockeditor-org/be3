use super::*;
use be_lib_glass::{GlassHang, GlassSide, SPILL};

#[test]
fn a_step_of_a_sliding_page_redraws_its_edge_alone() {
    let edge = |left: f32| {
        let look = GlassLook {
            plate: Some([9; 3]),
            only: Some(GlassSide::Left),
            hang: GlassHang::Page(0.0),
            ..GlassLook::CLEAR
        };
        let slab = EffectSlab {
            effect: NAME.to_owned(),
            panes: vec![EffectPane {
                rect: Rect::from_min_max(pos2(left, 0.0), pos2(1000.0, 300.0)),
                radii: [0.0; 4],
                fill: [0; 4],
                params: look.params(),
            }],
        };
        let glass = Layer::effect(&layer(2, 0.0, 1000.0), 1, slab);
        [
            (layer(1, 0.0, 1000.0), presented(7, 6, None)),
            (glass, Shown::Glass(Cut::default())),
        ]
    };
    let damage = changed_area(&edge(300.0), &edge(310.0), EYE)
        .expect("the same order")
        .shown;
    let (shown, room) = (damage.bounds(), SPILL + 12.0);
    assert!(
        shown.min.x >= 300.0 - room && shown.max.x <= 312.0 + room,
        "{shown:?}"
    );
}
