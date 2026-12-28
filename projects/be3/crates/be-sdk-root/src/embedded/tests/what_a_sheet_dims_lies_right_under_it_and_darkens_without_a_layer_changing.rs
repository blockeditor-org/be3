use super::*;
use crate::changes::changes;
use crate::children::{Children, Escaping};
use be_sdk_api::{ViewAnchor, ViewEdge};

/// The host draws what a sheet dims itself, over whatever others show beneath it, so all of a
/// frame of a moving sheet that its root hears is how dark that now is. It covers the display's
/// bars too, where no app shows anything.
#[test]
fn what_a_sheet_dims_lies_right_under_it_and_darkens_without_a_layer_changing() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    let display = Rect::from_min_max(pos2(0.0, 0.0), pos2(390.0, 800.0));
    let clear = Rect::from_min_max(pos2(0.0, 40.0), pos2(390.0, 780.0));
    let edge = ViewAnchor::Edge(ViewEdge::Bottom);
    executor.enter(|| {
        let app = on_two_screens();
        draws_dimming(&app, edge, clear, 40);
        let mut layers = Vec::new();
        let beside = display.translate(vec2(-390.0, 0.0));
        let mut escaping = Escaping::on(vec![beside, display]);
        Children::default().anchored_layers(&app, None, &mut layers, &mut escaping);
        let [scrim, sheet] = &layers[..] else {
            panic!("the sheet over what it dims: {layers:?}");
        };
        assert_eq!(scrim.id, LayerId::scrim_of(sheet.id));
        assert_eq!((scrim.surface, scrim.bounds()), (Surface::Fill, display));
        assert_eq!(
            scrim.input.hit,
            Area::Nowhere,
            "a press on it is the sheet's"
        );
        assert_eq!(scrim.fill, Some([0, 0, 0, 40]));

        let before = changes();
        draws_dimming(&app, edge, clear, 160);
        assert_eq!(app.scrim_colors(), [(scrim.id, [0, 0, 0, 160])]);
        assert_eq!(changes(), before, "it only darkened");
    });
}
