use super::*;

/// A preview asked for anew while its editor opens has another opened: the first would stay open in
/// its app, with no place showing it, and owe the root its frames for good.
#[test]
fn a_place_shows_the_editor_opened_for_it_last_alone() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let child = queued(1);
        let app = running("canvas", &[7, 8]);
        let opened = |editor| {
            Ok(Hosted {
                app: app.clone(),
                editor: EditorInstanceId(editor),
                name: "Canvas".to_owned(),
                preview: true,
                shows: Uuid::nil(),
                hosts_windows: false,
            })
        };
        let wake: Rc<dyn Fn()> = Rc::new(|| {});
        let shown = || child.hosted().map(|(_, editor)| editor.0);

        let first = Opener::new(&child.editor);
        let second = Opener::new(&child.editor);
        opened_editor(&first, opened(7), true, &wake);
        assert_eq!(shown(), None);
        opened_editor(&second, opened(8), true, &wake);
        assert_eq!(shown(), Some(8));

        let late = Opener::new(&child.editor);
        close(&child.editor, &mut Embedding::new(LayerId(5)), None);
        assert!(late.waits().is_none(), "its place closed meanwhile");
    });
}
