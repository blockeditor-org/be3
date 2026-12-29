use be_sdk_api::ViewAnchor;

use super::*;

/// What it opened is kept within the window's bounds, which the app reckons from where its screens
/// are. It may open it as they move, as a menu a timer opens does, from where it last heard they were.
#[test]
fn an_app_with_a_view_open_is_told_at_once_where_its_screens_went() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let app = on_two_screens();
        let shown_at = |top: f32| {
            let mut screens = app.state.borrow().asked.clone();
            for screen in &mut screens {
                screen.anchor_space = Some(AnchorSpace {
                    to_host: HostTransform {
                        origin: pos2(0.0, top),
                        scale: vec2(1.0, 1.0),
                    },
                    bounds: Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0)),
                    insets: Insets::default(),
                });
            }
            app.show(screens);
        };
        let told = || app.state.borrow().configured;
        let place = Rect::from_min_size(pos2(10.0, 10.0), vec2(100.0, 80.0));
        let opens = || draws_dimming(&app, ViewAnchor::Rect(place), place, 0);
        shown_at(100.0);
        draws(&app, Vec::new());
        let before = told();

        shown_at(90.0);
        assert_eq!(told(), before, "nothing of its is open");
        opens();
        assert_eq!(told(), before + 1, "it opened from where the screens were");
        opens();
        assert_eq!(told(), before + 1, "it heard where they are");

        shown_at(80.0);
        assert_eq!(told(), before + 2, "at once while it is open");
    });
}
