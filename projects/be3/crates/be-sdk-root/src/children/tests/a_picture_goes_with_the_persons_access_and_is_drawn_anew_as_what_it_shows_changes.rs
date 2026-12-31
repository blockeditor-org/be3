use be_wasm_stack_api::{Given, GivenNow, GivenOf, PreviewedHeads};
use thumbnails::{Contents, Thumb, Turn};

use super::*;

/// The stack says the heads of `blocks` are these.
fn heads(blocks: &[(u8, &[u8])]) {
    let given = blocks.iter().map(|(block, head)| GivenNow {
        of: GivenOf::Content(Uuid::from_bytes([*block; 16])),
        now: head.to_vec(),
    });
    thumbnails::previewed_at(PreviewedHeads {
        generation: 1,
        given: given.collect(),
        editors: Vec::new(),
    });
}

#[test]
fn a_picture_goes_with_the_persons_access_and_is_drawn_anew_as_what_it_shows_changes() {
    let child = queued(1);
    let inside = Given {
        of: GivenOf::Content(Uuid::from_bytes([2; 16])),
        was: b"first".to_vec(),
    };
    let of = Rc::new(Contents {
        given: vec![inside.clone()],
        ..Contents::default()
    });
    let kept = thumbnails::Picture {
        of,
        ..picture((384.0, 384.0))
    };
    *child.editor.thumbnail.borrow_mut() = Thumb::Kept(kept.clone());
    let next = || thumbnails::next_turn(&child, be_lib_geometry::vec2(100.0, 100.0), false);
    // Not listed yet as its thumbnail was asked for, as no head was read: not gone.
    heads(&[(1, b"")]);
    assert_eq!(next(), Turn::Stay);
    thumbnails::read_at(&child.editor, b"one");
    heads(&[(1, b"one"), (2, b"first")]);
    assert_eq!(next(), Turn::Stay);

    heads(&[(1, b"one"), (2, b"second")]);
    assert_eq!(next(), Turn::Ask, "the block inside it changed");
    assert_eq!(next(), Turn::Stay, "once");
    heads(&[(1, b"two"), (2, b"second")]);
    assert_eq!(next(), Turn::Ask, "its own did");
    thumbnails::read_at(&child.editor, b"one");
    assert_eq!(next(), Turn::Stay, "once, whatever is read then");

    // The block inside it is shared with the person no more.
    heads(&[(1, b"two"), (2, b"")]);
    assert_eq!(next(), Turn::Forget);
    let open = Thumb::Open {
        stale: Some(kept.clone()),
    };
    *child.editor.thumbnail.borrow_mut() = open;
    assert_eq!(next(), Turn::Unread, "its editor draws it as it is now");
    *child.editor.thumbnail.borrow_mut() = Thumb::Kept(picture((384.0, 384.0)));

    // Deleted, or shared with the person no more.
    heads(&[(1, b"")]);
    assert_eq!(next(), Turn::Forget);
    assert_eq!(next(), Turn::Stay, "its editor says so from then on");

    // A label its render left is tried again too once its block changed.
    *child.editor.thumbnail.borrow_mut() = Thumb::Failed(thumbnails::Failed {
        large: false,
        place: be_lib_geometry::vec2(100.0, 100.0),
        light: crate::settings::light(),
        given: vec![inside],
    });
    thumbnails::read_at(&child.editor, b"two");
    heads(&[(1, b"two"), (2, b"first")]);
    assert_eq!(next(), Turn::Stay);
    heads(&[(1, b"three"), (2, b"first")]);
    assert_eq!(next(), Turn::Ask);
    // Or one it placed, which its render may have failed for.
    let block = Uuid::from_bytes([1; 16]);
    thumbnails::remember_failed(block, b"content".to_vec());
    heads(&[(1, b"three"), (2, b"mended")]);
    assert_eq!(next(), Turn::Ask);
    assert!(!thumbnails::failed(block, b"content"));
}
