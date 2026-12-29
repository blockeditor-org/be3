use super::*;
use be_sdk_api::ViewAnchor;

#[test]
fn a_popovers_layer_says_its_drag_keeps_its_finger() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let app = running("app", &[1]);
        app.show_editor(EditorInstanceId(1), vec![crate::children::tests::screen()]);
        draws(&app, Vec::new());
        let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(40.0, 20.0));
        let mut state = app.state.quietly();
        let mut places = Places::default();
        let placement = AnchoredPlacement {
            parent: be_sdk_api::ViewId(7),
            anchor: ViewAnchor::Rect(rect),
            rect,
            dismiss_on_outside_press: true,
            trigger: None,
            keyboard: true,
            blocks_owner: false,
        };
        let place = Hung {
            placement,
            floating: vec![rect],
            dims: None,
            laid: None,
        };
        places.place(place, rect.size(), 1.0, Duration::ZERO);
        state.anchored.insert(
            ScreenId(1),
            Hanging {
                parent: be_sdk_api::ViewId(7),
                places,
                opened: 1,
            },
        );
        drop(state);
        let keeps = |keeps_finger: bool| {
            app.state.quietly().windows.insert(
                ScreenId(1),
                WindowRequests {
                    keeps_finger,
                    ..WindowRequests::default()
                },
            );
            app.anchored()[0].layer.keeps_finger
        };
        assert!(!keeps(false));
        assert!(keeps(true), "a second finger does nothing beside its drag");
    });
}
