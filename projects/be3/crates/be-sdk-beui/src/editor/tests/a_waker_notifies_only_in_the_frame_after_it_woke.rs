use super::*;

#[test]
fn a_waker_notifies_only_in_the_frame_after_it_woke() {
    let editor = OwnedEditor::new(EditorHost::default(), Uuid::new_v4());
    let _root = RootScope::new();
    let (waker, woken) = editor.woken();
    let runs = Rc::new(Cell::new(0));
    create_effect({
        let runs = Rc::clone(&runs);
        move || {
            woken.track();
            runs.set(runs.get() + 1);
        }
    });
    editor.begin_frame();
    flush();
    assert_eq!(runs.get(), 1, "a frame it did not wake leaves it alone");

    waker.wake();
    waker.wake();
    editor.begin_frame();
    flush();
    assert_eq!(runs.get(), 2, "wakes before one frame notify once");

    editor.begin_frame();
    flush();
    assert_eq!(runs.get(), 2, "and that frame alone");
}
