use super::*;

#[test]
fn the_timelines_ruler_has_room_for_large_text() {
    let mut fixture = Fixture::new();
    let clip = format!("video.clip.{}", fixture.insert(0));
    fixture.settle();
    let usual = fixture.editor.rect_of(&clip);

    fixture.editor.body_text(24.0);
    fixture.settle();
    let timeline = fixture.editor.rect_of("video.timeline");
    let larger = fixture.editor.rect_of(&clip);
    assert_eq!(larger.top() - timeline.top(), 36.0, "beneath the ruler");
    assert_eq!(larger.height(), usual.height());
    fixture
        .editor
        .snapshot("the_timelines_ruler_has_room_for_large_text");
}
