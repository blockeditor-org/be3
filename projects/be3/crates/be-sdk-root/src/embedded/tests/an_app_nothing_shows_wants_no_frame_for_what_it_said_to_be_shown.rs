use super::*;

#[test]
fn an_app_nothing_shows_wants_no_frame_for_what_it_said_to_be_shown() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let app = running("app", &[1]);
        holds_docked(&app, std::iter::once(ChildId(1)));
        {
            let mut state = app.state.quietly();
            state.placing = true;
            state.drags.push((EditorInstanceId(1), None));
            state.dropped.push((EditorInstanceId(1), None));
            state.told.push((EditorInstanceId(1), ShellMessage::Paste));
        }
        let owed = || app.state.borrow().read_owed();
        assert_eq!(owed().len(), 5, "what shows it reads each with a frame");
        app.unshown();
        assert_eq!(owed(), Vec::<&str>::new());
    });
}
