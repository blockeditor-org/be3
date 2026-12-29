use super::*;

/// A sheet laid out taller goes up with the picture of that, not with the one it had.
#[test]
fn a_sheet_that_grows_goes_up_with_its_picture() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(grows);
}

fn grows() {
    let app = on_two_screens();
    let bottom = be_sdk_api::ViewAnchor::Edge(be_sdk_api::ViewEdge::Bottom);
    let sheet = |top: f32| Rect::from_min_max(pos2(0.0, top), pos2(400.0, 300.0));
    let asked = |top: f32| {
        let height = 300.0 - top;
        let whole = crate::children::tests::screen();
        let hung = ScreenRequest {
            screen: ScreenId(2),
            view: be_sdk_api::ViewId(2),
            metrics: be_sdk_api::ViewportMetrics {
                logical: vec2(400.0, height),
                pixel_width: 400,
                pixel_height: height as u32,
                ..whole.metrics
            },
            ..whole.clone()
        };
        let parent = ScreenRequest {
            view: be_sdk_api::ViewId(1),
            ..whole
        };
        app.show_editor(EditorInstanceId(1), vec![parent, hung]);
    };
    let shown = || {
        let views = app.anchored();
        let view = views.first().expect("the sheet shows");
        (view.placement.rect, view.layer.size.1)
    };
    asked(200.0);
    draws_dimming(&app, bottom, sheet(200.0), 9);
    assert_eq!(shown(), (sheet(200.0), 100));

    asked(50.0);
    let mut late = draws_dimming_late(&app, bottom, sheet(50.0), 9);
    let present = late.pop().expect("the frame is presented");
    app.state.quietly().take_in(late, false);
    assert_eq!(shown(), (sheet(200.0), 100), "it is yet to be drawn taller");
    app.state.quietly().take_in(vec![present], false);
    assert_eq!(shown(), (sheet(50.0), 250));
}
