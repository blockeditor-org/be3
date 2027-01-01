use thumbnails::{Contents, Thumb};

use super::*;

/// A blank tile says nothing: its placer draws the block's icon and name until it has something to
/// picture, both while its editor draws it and from a kept picture, with no editor open.
#[test]
fn a_preview_of_a_block_with_nothing_to_picture_is_shown_as_its_label() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let mut child = queued(1);
        child.placed = true;
        *child.editor.thumbnail.borrow_mut() = Thumb::Live;
        let app = running("text", &[3]);
        shows(&child, &app, EditorInstanceId(3));
        assert_eq!(child.shown_preview(), ShownPreview::View);
        app.empties(preview_screen_of(EditorInstanceId(3)));
        assert_eq!(child.shown_preview(), ShownPreview::Empty);
        assert!(thumbnails::contents(&child, thumbnails::Shows::of(Vec::new())).empty);

        let kept = queued(2);
        let keeps = |empty| {
            let of = Rc::new(Contents {
                empty,
                ..Contents::default()
            });
            *kept.editor.thumbnail.borrow_mut() = Thumb::Kept(thumbnails::Picture {
                of,
                ..picture((384.0, 288.0))
            });
            kept.shown_preview()
        };
        assert_eq!(keeps(true), ShownPreview::Empty);
        assert_eq!(keeps(false), ShownPreview::View);
    });
}
