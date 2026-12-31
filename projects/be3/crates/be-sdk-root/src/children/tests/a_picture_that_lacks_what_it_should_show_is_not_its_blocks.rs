use super::*;
use thumbnails::Thumb;

/// Who opens the block next would be shown the gap a device that could not draw what lies in it
/// left, and no change of the block's would end that.
#[test]
fn a_picture_that_lacks_what_it_should_show_is_not_its_blocks() {
    let outer = queued(1);
    let whole = |showing: Showing, thumb: Thumb| {
        let mut inner = queued(2);
        inner.placed = true;
        *inner.editor.showing.borrow_mut() = showing;
        *inner.editor.thumbnail.borrow_mut() = thumb;
        outer.editor.nested.borrow_mut().shown = vec![inner];
        let contents = shown_by(&outer);
        assert_eq!(
            thumbnails::given_in(&outer).1.len(),
            1,
            "it says its name at the least"
        );
        contents.whole
    };
    let kept = picture((384.0, 384.0));
    assert!(whole(Showing::Opening, Thumb::Kept(kept.clone())));
    let of = Rc::new(thumbnails::Contents {
        whole: false,
        ..thumbnails::Contents::clone(&kept.of)
    });
    let lacking = thumbnails::Picture { of, ..kept.clone() };
    assert!(!whole(Showing::Opening, Thumb::Kept(lacking)));

    let asking = |stale| Thumb::Asking { stale };
    assert!(
        !whole(Showing::Opening, asking(Some(kept.clone()))),
        "of older content"
    );
    let late = |stale| Thumb::Late {
        stale,
        again: false,
    };
    assert!(!whole(Showing::Label, late(None)));
    assert!(!whole(Showing::Opening, late(Some(kept))));
    let failed = Thumb::Failed(thumbnails::Failed {
        large: false,
        place: be_lib_geometry::vec2(100.0, 100.0),
        light: false,
        shows: thumbnails::Shows::of(Vec::new()),
    });
    assert!(!whole(Showing::Label, failed));

    // No device draws more of these.
    assert!(
        whole(Showing::Label, Thumb::Live),
        "its editor draws no preview"
    );
    // One offline knows too little to say that no app opens it.
    let unopened = || Showing::Failed("no app opens it".to_owned());
    assert!(!whole(unopened(), Thumb::Live));
    thumbnails::connected(true);
    assert!(whole(unopened(), Thumb::Live));

    // One that is open above is shown wherever that is not so, unless it is the block drawn.
    let left_out = |id| {
        let mut inner = queued(id);
        inner.placed = true;
        *inner.editor.showing.borrow_mut() = Showing::Failed(ALREADY_OPEN_ABOVE.to_owned());
        *inner.editor.thumbnail.borrow_mut() = Thumb::Live;
        let block = inner.block;
        outer.editor.nested.borrow_mut().shown = vec![inner];
        let contents = shown_by(&outer);
        assert!(contents.whole);
        (block, contents.above)
    };
    assert!(left_out(1).1.is_empty());
    let (block, above) = left_out(2);
    assert_eq!(above, Vec::from_iter(block));
}
