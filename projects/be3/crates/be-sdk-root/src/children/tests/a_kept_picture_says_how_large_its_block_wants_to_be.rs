use be_wasm_stack_api::IntrinsicSize;
use thumbnails::{Contents, Thumb};

use super::*;

/// Who places a preview gives it the room its block wants (a text's card), also while it is shown as
/// a kept picture and no editor is open to say.
#[test]
fn a_kept_picture_says_how_large_its_block_wants_to_be() {
    let child = queued(1);
    assert_eq!(child.room(), None, "nothing says yet");
    let of = Rc::new(Contents {
        intrinsic: Some(IntrinsicSize {
            width: 640,
            height: 480,
        }),
        ..Contents::default()
    });
    let kept = thumbnails::Picture {
        of,
        ..picture((384.0, 288.0))
    };
    *child.editor.thumbnail.borrow_mut() = Thumb::Kept(kept);
    let wanted = ViewSize {
        width: 640.0,
        height: 480.0,
    };
    assert_eq!(child.room(), Some(wanted));
}
