use super::*;
use crate::embedded::tests::{draws_hung, glass, on_two_screens};

#[test]
fn what_a_view_and_its_popover_lie_on_is_listed_right_under_each() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let app = on_two_screens();
        let hung = rect((50.0, 60.0), (90.0, 80.0));
        let slabs = [(ScreenId(1), glass(40.0)), (ScreenId(2), glass(30.0))];
        draws_hung(&app, hung, &slabs);
        let children = Children::default();
        let mut layers = Vec::new();
        let mut escaping = Escaping::default();
        let page = app.layer(ScreenId(1), Pos2::ZERO).expect("the page shows");
        let page = app.lying(page);
        children.layers(&screen(), page, None, &mut layers, &mut escaping);
        children.anchored_layers(&app, None, &mut layers, &mut escaping);

        let [page, popover] = [1, 2].map(|screen| app.layer_id(ScreenId(screen)));
        let order: Vec<LayerId> = layers.iter().map(|layer| layer.id).collect();
        assert_eq!(
            order,
            [
                LayerId::effect_of(page, 0),
                page,
                LayerId::effect_of(popover, 0),
                popover
            ]
        );
        assert_eq!(
            layers[2].bounds(),
            rect((50.0, 60.0), (80.0, 80.0)),
            "where the popover hangs"
        );
    });
}
