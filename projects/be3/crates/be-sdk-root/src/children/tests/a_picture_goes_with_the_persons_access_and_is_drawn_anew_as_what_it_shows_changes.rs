use be_wasm_stack_api::{NestedPicture, PreviewedHead};
use thumbnails::{Contents, Thumb, Turn};

use super::*;

/// The stack says the heads of `blocks` are these.
fn heads(blocks: &[(u8, &[u8])]) {
    let heads = blocks.iter().map(|(block, head)| PreviewedHead {
        block: Uuid::from_bytes([*block; 16]),
        head: head.to_vec(),
    });
    thumbnails::previewed_at(heads.collect());
}

#[test]
fn a_picture_goes_with_the_persons_access_and_is_drawn_anew_as_what_it_shows_changes() {
    let child = queued(1);
    let inside = NestedPicture {
        block: Uuid::from_bytes([2; 16]),
        source: Vec::new(),
    };
    let of = Rc::new(Contents {
        nested: vec![inside],
        ..Contents::default()
    });
    let kept = thumbnails::Picture {
        of,
        ..picture((384.0, 384.0))
    };
    *child.editor.thumbnail.borrow_mut() = Thumb::Kept(kept);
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

    // Deleted, or shared with the person no more.
    heads(&[(1, b"")]);
    assert_eq!(next(), Turn::Forget);
    assert_eq!(next(), Turn::Stay, "its editor says so from then on");

    // A label its render left is tried again too once its block changed.
    *child.editor.thumbnail.borrow_mut() = Thumb::Failed { large: false };
    thumbnails::read_at(&child.editor, b"two");
    heads(&[(1, b"two")]);
    assert_eq!(next(), Turn::Stay);
    heads(&[(1, b"three")]);
    assert_eq!(next(), Turn::Ask);
}
