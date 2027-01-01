use super::*;

const EDITOR: EditorInstanceId = EditorInstanceId(1);
const PREVIEW: ScreenId = ScreenId(2);

/// Shown again, it may have something by now: its label stands only until it is painted so.
#[test]
fn that_a_view_has_nothing_to_picture_goes_with_its_screen() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let app = on_two_screens();
        draws_lying(&app, 1, &[]);
        app.empties(PREVIEW);
        assert!(app.empty(PREVIEW));

        let asked = app.screens();
        app.show_editor(EDITOR, vec![asked[0].clone()]);
        draws_lying(&app, 11, &[]);
        assert!(!app.empty(PREVIEW), "its screen went");
    });
}
