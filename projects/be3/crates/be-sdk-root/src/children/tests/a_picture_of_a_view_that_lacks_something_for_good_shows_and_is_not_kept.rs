use super::*;

/// Another device may well show what this one could not read. A block the person cannot read shows
/// that it is so, as it should.
#[test]
fn a_picture_of_a_view_that_lacks_something_for_good_shows_and_is_not_kept() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let outer = queued(1);
        let mut inner = queued(2);
        inner.placed = true;
        *inner.editor.thumbnail.borrow_mut() = thumbnails::Thumb::Live;
        let app = running("inner", &[3]);
        shows(&inner, &app, EditorInstanceId(3));
        let shown = Rc::clone(&inner.editor);
        outer.editor.nested.borrow_mut().shown = vec![inner];
        assert!(thumbnails::contents(&outer).whole);

        app.fails(preview_screen_of(EditorInstanceId(3)));
        assert!(thumbnails::contents(&outer).whole, "it cannot be read");
        thumbnails::read_at(&shown, b"head");
        assert!(!thumbnails::contents(&outer).whole);

        thumbnails::connected(false);
        let lacks = || thumbnails::lacks(&app, preview_screen_of(EditorInstanceId(3)));
        assert!(lacks(), "it may come once the stack connects");
        thumbnails::connected(true);
        assert!(!lacks(), "its render ends");
    });
}
