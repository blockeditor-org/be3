use super::*;
use crate::changes::changes;
use crate::children::{Children, Escaping};
use be_sdk_api::ViewAnchor;

/// A text half out of its canvas's sight opens a dialog: what lies beside the canvas stays as
/// bright as it was.
#[test]
fn a_dialog_dims_no_more_than_shows_of_the_view_it_is_opened_in() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    let view = Rect::from_min_max(pos2(0.0, 0.0), pos2(400.0, 300.0));
    let shown = Rect::from_min_max(pos2(0.0, 0.0), pos2(150.0, 300.0));
    executor.enter(|| {
        let app = on_two_screens();
        draws_dimming(&app, ViewAnchor::Rect(view), view, 40);
        let dims = |owner: Option<Rect>| {
            let mut layers: Vec<Layer> = (owner.iter())
                .map(|clip| Layer {
                    clip: *clip,
                    ..app
                        .layer(ScreenId(1), pos2(20.0, 10.0))
                        .expect("it is drawn")
                })
                .collect();
            let mut escaping = Escaping::default();
            Children::default().anchored_layers(&app, None, &mut layers, &mut escaping);
            let mut dims = layers.iter().filter(|layer| layer.surface == Surface::Fill);
            dims.next().map(Layer::bounds)
        };
        assert_eq!(
            dims(Some(shown)),
            Some(Rect::from_min_max(pos2(20.0, 10.0), pos2(170.0, 300.0)))
        );
        assert_eq!(dims(None), None, "it is out of sight");

        let before = changes();
        let half = Rect::from_min_max(view.min, pos2(400.0, 150.0));
        draws_dimming(&app, ViewAnchor::Rect(view), half, 40);
        assert_ne!(changes(), before, "it dims less of the view");
    });
}
