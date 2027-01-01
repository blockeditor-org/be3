use super::*;

/// What a block shows may come late (a large file, a device offline): its render is not given up
/// nor remembered as failed, and holds up no other.
#[test]
fn a_thumbnail_whose_view_still_loads_past_the_timeout_gives_up_its_turn_and_waits_on() {
    let child = wanted(placed(rect((0.0, 0.0), (100.0, 100.0)), ChildMode::Preview));
    *child.editor.thumbnail.borrow_mut() = thumbnails::Thumb::Rendering {
        stale: None,
        app: "be3.image".to_owned(),
        source: vec![1],
        own: false,
        large: false,
        keeping: false,
        slot: Some(thumbnails::Slot::taken(Duration::ZERO, 0)),
    };
    let Shown::Block(block) = &child.shown else {
        panic!("a block is placed");
    };
    assert!(!thumbnails::gave_up(
        &child.editor,
        Duration::ZERO,
        thumbnails::Progress::Loading
    ));
    let late = thumbnails::RENDER_TIMEOUT + Duration::from_millis(1);
    assert!(!thumbnails::gave_up(
        &child.editor,
        late,
        thumbnails::Progress::Loading
    ));
    assert_eq!(thumbnails::running(), 0, "the next in turn may start");
    assert!(thumbnails::rendering(&child.editor));

    // What it waited for came: it is drawn, and kept, however late.
    assert!(!thumbnails::gave_up(
        &child.editor,
        late * 2,
        thumbnails::Progress::Loaded
    ));
    assert!(thumbnails::kept_as(
        &child.editor,
        Some(picture((384.0, 384.0)))
    ));
    assert!(!thumbnails::failed(block.block, &[1]));
}
