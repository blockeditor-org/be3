use super::*;
use thumbnails::{Thumb, Turn};

/// What the preview of one that is `thumb` in a place `place` big does next, which it did once.
fn next(thumb: Thumb, place: (f32, f32)) -> Turn {
    let child = queued(1);
    *child.editor.thumbnail.borrow_mut() = thumb;
    thumbnails::next_turn(&child, be_lib_geometry::vec2(place.0, place.1), false)
}

#[test]
fn a_preview_is_drawn_anew_only_where_its_picture_does_not_serve() {
    let kept = |size| Thumb::Kept(picture(size));
    assert_eq!(next(kept((384.0, 192.0)), (100.0, 50.0)), Turn::Stay);
    assert_eq!(
        next(kept((384.0, 192.0)), (100.0, 80.0)),
        Turn::Ask,
        "another shape"
    );
    let other = thumbnails::Picture {
        light: !crate::settings::light(),
        ..picture((384.0, 192.0))
    };
    assert_eq!(
        next(Thumb::Kept(other), (100.0, 50.0)),
        Turn::Ask,
        "another theme"
    );

    // Drawn as large as its place, up to what a preview is painted at the most.
    assert_eq!(next(kept((384.0, 192.0)), (800.0, 400.0)), Turn::Ask);
    assert_eq!(next(kept((800.0, 400.0)), (800.0, 400.0)), Turn::Stay);
    assert_eq!(next(kept((2048.0, 1024.0)), (6000.0, 3000.0)), Turn::Stay);

    // One drawn for its own place serves it, however thin, and nothing is drawn under a pixel.
    assert_eq!(next(kept((384.0, 2.56)), (300.0, 2.0)), Turn::Stay);
    let thin = (15.0, 0.75);
    assert_eq!(next(kept((384.0, 19.2)), thin), Turn::Hide);
    assert_eq!(next(Thumb::Unseen { stale: None }, thin), Turn::Stay);
    assert_eq!(next(Thumb::Unseen { stale: None }, (30.0, 1.5)), Turn::Ask);

    // A label its render left stays until its place is a large one, or another picture suits it.
    let light = crate::settings::light();
    let failed = |large, light| {
        Thumb::Failed(thumbnails::Failed {
            large,
            place: be_lib_geometry::vec2(100.0, 50.0),
            light,
            shows: thumbnails::Shows::of(Vec::new()),
        })
    };
    assert_eq!(next(failed(false, light), (100.0, 50.0)), Turn::Stay);
    assert_eq!(next(failed(false, light), (800.0, 400.0)), Turn::Ask);
    assert_eq!(next(failed(true, light), (800.0, 400.0)), Turn::Stay);
    assert_eq!(next(failed(false, light), (100.0, 80.0)), Turn::Ask);
    assert_eq!(next(failed(false, !light), (100.0, 50.0)), Turn::Ask);
}
