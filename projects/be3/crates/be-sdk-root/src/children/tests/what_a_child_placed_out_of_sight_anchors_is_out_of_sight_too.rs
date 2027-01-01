use super::*;
use crate::embedded::tests::{draws_dimming, on_two_screens};

#[test]
fn what_a_child_placed_out_of_sight_anchors_is_out_of_sight_too() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let (placer, app) = (on_two_screens(), on_two_screens());
        let sheet = rect((10.0, 10.0), (100.0, 90.0));
        draws_dimming(&app, be_sdk_api::ViewAnchor::Rect(sheet), sheet, 0);
        let anchored = |opacity: f32, framing: bool| {
            let mut child = up(1, ChildMode::Live);
            shows(&child, &app, EditorInstanceId(1));
            child.placement.opacity = opacity;
            child.framing = framing;
            let mut layers = Vec::new();
            let mut escaping = Escaping::on(Vec::new());
            placing(vec![child]).anchored_layers(&placer, None, &mut layers, &mut escaping);
            layers
                .iter()
                .any(|layer| layer.id == app.anchored()[0].layer.id)
        };
        assert!(anchored(1.0, false));
        assert!(!anchored(0.0, false));
        assert!(anchored(0.0, true), "it shows as it takes the frame");
    });
}
