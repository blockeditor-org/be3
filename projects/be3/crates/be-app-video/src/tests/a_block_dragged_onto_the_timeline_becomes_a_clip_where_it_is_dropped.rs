use super::*;

/// A block another editor drags over the timeline shows where its clip would go, and dropped
/// becomes one there; a video that cannot be changed takes nothing.
#[test]
fn a_block_dragged_onto_the_timeline_becomes_a_clip_where_it_is_dropped() {
    let (mut fixture, first) = editor_with_clip();
    let block = Uuid::from_u128(9);
    let clip = fixture.editor.rect_of(&format!("video.clip.{first}"));
    let after = Pos2::new(clip.right() + 40.0, clip.center().y);

    fixture.editor.host().set_editable(false);
    fixture.settle();
    fixture
        .editor
        .drag_block(after, block, CounterContent::CONTENT_TYPE, true);
    fixture.settle();
    assert_eq!(fixture.editor.take_drops(), [None], "it can only be read");
    fixture.editor.host().set_editable(true);
    fixture.settle();

    fixture
        .editor
        .drag_block(after, block, CounterContent::CONTENT_TYPE, false);
    fixture.settle();
    assert!(fixture.editor.said().accepts_drag);
    fixture
        .editor
        .snapshot("a_block_dragged_over_the_timeline_shows_where_its_clip_goes");
    fixture
        .editor
        .drag_block(after, block, CounterContent::CONTENT_TYPE, true);
    fixture.settle();
    assert!(matches!(fixture.editor.take_drops()[..], [Some(_)]));
    let video = fixture.video();
    assert_eq!(video.clips().len(), 2);
    assert_eq!(
        (video.clips()[0].id, video.clips()[1].block_id),
        (first, block),
        "it goes in after the clip it was dropped past"
    );
}
