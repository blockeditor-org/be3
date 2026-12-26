use super::*;
use crate::Kept;

#[test]
fn a_view_is_listed_at_the_raster_it_is_presented_at_late() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let app = running("app", &[1]);
        let screen = ScreenId(1);
        app.show_editor(EditorInstanceId(1), vec![crate::children::tests::screen()]);
        draws(&app, Vec::new());
        let mut kept = Kept::default();
        let mut listed = || kept.get(|| app.layer(screen, Pos2::ZERO)).clone();
        let before = listed().expect("it shows");

        // The person zooms the window: the app lays out at twice the raster in the same pixels
        // and the same surface, and its present is taken in with the root's next frame.
        let mut state = app.state.quietly();
        let sent = drawing(&state, Vec::new(), 2000);
        state.take_in(sent, true);
        drop(state);
        assert_eq!(listed().as_ref(), Some(&before));
        app.state.quietly().take_in(Vec::new(), false);
        let after = listed().expect("it shows");
        assert_eq!(after.size, before.size);
        assert_ne!(after.transform, before.transform);
    });
}
