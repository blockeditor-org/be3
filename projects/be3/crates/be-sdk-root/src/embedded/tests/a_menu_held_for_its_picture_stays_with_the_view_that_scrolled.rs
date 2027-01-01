use super::*;

/// A menu's view scrolls and rests, and the app lays the menu out anew, larger: until that is drawn
/// the menu shows as it was, where the scroll took it, not where it was before that.
#[test]
fn a_menu_held_for_its_picture_stays_with_the_view_that_scrolled() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(scrolls);
}

fn scrolls() {
    let app = on_two_screens();
    let menu = |top: f32, height: f32| Rect::from_min_size(pos2(0.0, top), vec2(400.0, height));
    let by = be_sdk_api::ViewAnchor::Rect(menu(0.0, 10.0));
    let asked = |top: f32, height: f32| {
        let mut whole = crate::children::tests::screen();
        whole.anchor_space = Some(AnchorSpace {
            to_host: HostTransform {
                origin: pos2(0.0, top),
                scale: vec2(1.0, 1.0),
            },
            bounds: Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0)),
            insets: Default::default(),
        });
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
    let shown = || app.anchored()[0].placement.rect;
    asked(100.0, 80.0);
    draws_dimming(&app, by, menu(110.0, 80.0), 9);
    assert_eq!(shown(), menu(110.0, 80.0));
    asked(40.0, 80.0);
    assert_eq!(shown(), menu(50.0, 80.0), "it goes along with its view");

    asked(40.0, 120.0);
    let mut late = draws_dimming_late(&app, by, menu(50.0, 120.0), 9);
    let present = late.pop().expect("the frame is presented");
    app.state.quietly().take_in(late, false);
    assert_eq!(shown(), menu(50.0, 80.0), "it is yet to be drawn taller");
    asked(30.0, 120.0);
    assert_eq!(shown(), menu(40.0, 80.0), "and still goes along");
    app.state.quietly().take_in(vec![present], false);
    assert_eq!(shown(), menu(40.0, 120.0));

    // The app keeps it where it is, so its layout says nothing of it.
    let mut state = app.state.quietly();
    state.send_screens();
    let mut sent = drawing(&state, Vec::new(), 1.0);
    for heard in &mut sent {
        if let Heard::LaidOut(commit) = heard {
            commit.reports.clear();
        }
    }
    state.take_in(sent, false);
    drop(state);
    assert_eq!(shown(), menu(50.0, 120.0), "where that layout left it");
}
