use super::*;

use be_sdk_api::{DisplayMode, DisplaysWatch, HostDisplay, Rotation, Watched};

fn monitor(width: u32) -> HostDisplay {
    let mode = DisplayMode {
        width,
        height: 1440,
        refresh_millihertz: 239_970,
    };
    HostDisplay {
        id: "DEL|DELL AW2524H|7XQ2B34".to_owned(),
        name: "DELL AW2524H".to_owned(),
        connector: "DP-1".to_owned(),
        modes: vec![mode],
        default: mode,
        current: mode,
        rotation: Rotation::Normal,
        rect: be_lib_geometry::Rect::ZERO,
        scale: 1.0,
        default_scale: 1.0,
    }
}

/// An app granted be3:desktop, on a host that runs as a desktop.
fn desktop_app() -> AppManifest {
    be_host_grants::published::run_as_desktop(true);
    AppManifest {
        extensions: vec!["be3:desktop".to_owned()],
        ..app()
    }
}

/// What the editor's watch of the displays is told from now on.
fn watch_displays(editor: &mut Editor) -> Rc<RefCell<Vec<Vec<HostDisplay>>>> {
    let told = Rc::new(RefCell::new(Vec::new()));
    let telling = Rc::clone(&told);
    let parent = editor.editor();
    editor.app.enter(|| {
        let mut watch = with_parent(parent, DisplaysWatch::open);
        spawn(async move {
            while let Some(value) = watch.recv().await {
                telling.borrow_mut().push(value);
            }
        });
    });
    editor.step();
    told
}

/// What the host publishes reaches an editor once it watches it, each value once; an app run
/// again (its run before let go of) is told the value again as it watches.
#[test]
fn a_published_value_reaches_an_editor_watching_it_and_an_app_run_again() {
    let first = vec![monitor(2560)];
    be_host_base::watches::publish::<DisplaysWatch>(&first);
    let mut editor = Editor::open_in(&desktop_app(), Uuid::nil(), Uuid::nil());
    let told = watch_displays(&mut editor);
    assert_eq!(
        told.take(),
        [first],
        "told what was published before it watched"
    );
    editor.step();
    assert!(told.borrow().is_empty(), "a value is told once");

    let second = vec![monitor(1920)];
    be_host_base::watches::publish::<DisplaysWatch>(&second);
    editor.step();
    assert_eq!(told.take(), [second.clone()]);

    drop(editor);
    let mut editor = Editor::open_in(&desktop_app(), Uuid::nil(), Uuid::nil());
    let told = watch_displays(&mut editor);
    assert_eq!(told.take(), [second], "an app run again is told again");
}
