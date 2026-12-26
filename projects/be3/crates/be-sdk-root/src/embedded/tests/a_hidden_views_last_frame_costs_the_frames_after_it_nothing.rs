use super::*;
use crate::Kept;

#[test]
fn a_hidden_views_last_frame_costs_the_frames_after_it_nothing() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let app = running("app", &[1]);
        let main = crate::children::tests::screen();
        let mut bar = main.clone();
        bar.screen = ScreenId(2);
        bar.view = ViewId(7);
        app.show_editor(EditorInstanceId(1), vec![main.clone(), bar]);
        draws(&app, Vec::new());
        app.show_editor(EditorInstanceId(1), vec![main]);
        draws(&app, Vec::new());
        assert!(
            app.state.borrow().run.shown.keeps(ScreenId(2)),
            "the hidden view's last frame is kept"
        );

        let mut made = 0;
        let mut kept = Kept::default();
        for _ in 0..3 {
            kept.get(|| made += 1);
            draws(&app, Vec::new());
        }
        assert_eq!(made, 1);
    });
}
