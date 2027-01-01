use super::*;

/// A page scrolls what it places: the size of a place, its far edge less its near one, is a hair
/// off at each step.
#[test]
fn an_app_whose_screen_only_moves_is_told_with_what_it_hears_next() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let app = running("canvas", &[1]);
        let window = std::cell::Cell::new(844.0);
        let shown_at = |top: f32, height: f32| {
            let mut screen = crate::children::tests::screen();
            screen.metrics.logical.y = (top + height) - top;
            screen.metrics.pixel_height = crate::pixels_over(screen.metrics.logical.y, 1.0);
            screen.anchor_space = Some(AnchorSpace {
                to_host: HostTransform {
                    origin: pos2(10.3, top),
                    scale: vec2(1.0, 1.0),
                },
                bounds: Rect::from_min_size(Pos2::ZERO, vec2(411.0, window.get())),
                insets: Default::default(),
            });
            app.show(vec![screen]);
        };
        let told = || app.state.borrow().configured;
        let due = || app.state.borrow().run.pacing.needs();
        let asked = || {
            let mut state = app.state.quietly();
            state.pass += 1;
            state.ask()
        };
        shown_at(700.0, 243.7);
        assert_eq!(asked(), Ask::Draw);
        draws(&app, Vec::new());
        let before = told();
        assert!(!due(), "it drew what it was told");

        for step in 1..100 {
            shown_at(700.0 - step as f32 * 3.37, 243.7);
        }
        assert_eq!(told(), before, "it only moved");
        assert!(!due());

        let heard = Heard::FrameNeeded {
            for_another_app: false,
        };
        app.state.quietly().heard(heard);
        assert_eq!(asked(), Ask::Draw);
        assert_eq!(told(), before + 1, "with the frame it asks for");
        draws(&app, Vec::new());

        shown_at(300.0, 243.7);
        let mut state = app.state.quietly();
        let screen = state.run.screens[0].screen;
        state.send_for_frame(vec![AppCall::Input(AppInput::Batch(InputBatch::new(
            screen, false,
        )))]);
        drop(state);
        assert_eq!(told(), before + 2, "with input");
        draws(&app, Vec::new());

        shown_at(300.0, 260.0);
        assert_eq!(told(), before + 3, "at once where it is resized");
        window.set(520.0);
        shown_at(300.0, 260.0);
        assert_eq!(told(), before + 4, "or the window it is in");
        let mut screens = app.state.borrow().asked.clone();
        let space = screens[0].anchor_space.take();
        app.show(screens.clone());
        assert_eq!(told(), before + 5, "or has no window to hang things in");
        screens[0].anchor_space = space;
        app.show(screens);
        assert_eq!(told(), before + 6, "or has one again");
    });
}
