use be_wasm_stack_api::{Given, GivenOf, PictureStands, PreviewedHead, PreviewedHeads};
use thumbnails::{Contents, Shows, Thumb, Turn};

use super::*;

/// The stack says that block 1's head is `head`, and how what `picture` shows of others stands.
fn heads(head: &[u8], picture: Option<(&Child, Option<u64>)>) {
    let pictures = picture.map(|(child, now)| {
        let id = thumbnails::given(child).expect("it was given something").id;
        PictureStands { id, now }
    });
    thumbnails::previewed_at(PreviewedHeads {
        generation: 1,
        heads: vec![PreviewedHead {
            block: Uuid::from_bytes([1; 16]),
            head: head.to_vec(),
        }],
        pictures: pictures.into_iter().collect(),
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
        shows: Shows::of(vec![inside.clone()]),
        ..Contents::default()
    });
    let kept = thumbnails::Picture {
        of,
        ..picture((384.0, 384.0))
    };
    *child.editor.thumbnail.borrow_mut() = Thumb::Kept(kept.clone());
    let next = || thumbnails::next_turn(&child, be_lib_geometry::vec2(100.0, 100.0), false);
    // Not listed yet as its thumbnail was asked for, as no head was read: not gone.
    heads(b"", None);
    assert_eq!(next(), Turn::Stay);
    thumbnails::read_at(&child.editor, b"one");
    heads(b"one", None);
    assert_eq!(next(), Turn::Stay);

    heads(b"one", Some((&child, Some(2))));
    assert_eq!(next(), Turn::Ask, "the block inside it changed");
    assert_eq!(next(), Turn::Stay, "once");
    heads(b"two", Some((&child, Some(2))));
    assert_eq!(next(), Turn::Ask, "its own did");
    thumbnails::read_at(&child.editor, b"one");
    assert_eq!(next(), Turn::Stay, "once, whatever is read then");

    // The block inside it is shared with the person no more.
    heads(b"two", Some((&child, None)));
    assert_eq!(next(), Turn::Forget);
    let open = Thumb::Open {
        stale: Some(kept.clone()),
    };
    *child.editor.thumbnail.borrow_mut() = open;
    assert_eq!(next(), Turn::Unread, "its editor draws it as it is now");
    *child.editor.thumbnail.borrow_mut() = Thumb::Kept(picture((384.0, 384.0)));

    // Deleted, or shared with the person no more.
    heads(b"", None);
    assert_eq!(next(), Turn::Forget);
    assert_eq!(next(), Turn::Stay, "its editor says so from then on");

    // A label its render left is tried again too once its block changed.
    *child.editor.thumbnail.borrow_mut() = Thumb::Failed(thumbnails::Failed {
        large: false,
        place: be_lib_geometry::vec2(100.0, 100.0),
        light: crate::settings::light(),
        shows: Shows::of(vec![inside]),
    });
    thumbnails::read_at(&child.editor, b"two");
    heads(b"two", None);
    assert_eq!(next(), Turn::Stay);
    heads(b"three", None);
    assert_eq!(next(), Turn::Ask);
    // Or one it placed, which its render may have failed for.
    let block = Uuid::from_bytes([1; 16]);
    thumbnails::remember_failed(block, b"content".to_vec());
    heads(b"three", Some((&child, Some(3))));
    assert_eq!(next(), Turn::Ask);
    assert!(!thumbnails::failed(block, b"content"));
}
