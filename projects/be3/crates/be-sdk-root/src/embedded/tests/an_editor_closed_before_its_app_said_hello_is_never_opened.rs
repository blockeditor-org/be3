use be_wasm_ops::guest::{Executor, Serve};

use super::*;

/// The app is told of each editor it is served as it says hello, and nothing waits for one that
/// closed before.
#[test]
fn an_editor_closed_before_its_app_said_hello_is_never_opened() {
    let root = Executor::new(Box::new(|_, _| {
        Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    root.enter(|| {
        let embedded = running("app", &[]);
        let (closed, kept) = (EditorInstanceId(7), EditorInstanceId(8));
        {
            let mut state = embedded.state.quietly();
            state.started = false;
            for editor in [closed, kept] {
                state.served.insert(editor, "grant".to_owned());
            }
        }
        embedded.close_editor(closed);
        let state = embedded.state.quietly();
        assert!(state.closing.is_empty(), "no app is waited for to close it");
        assert!(state.served.keys().eq([&kept]));
    });
}
