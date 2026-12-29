use super::*;

/// What happens while an editor is busy waits for it in one list, in order, a later event in
/// place of one it makes moot, but all a host channel carried kept; an editor asked to do something is heard
/// answering it once.
#[test]
fn an_editor_reads_what_happens_around_it_and_answers_what_it_is_asked() {
    let mut editing = Editing::open();
    editing.happens(reveal("first"));
    assert!(!editing.holding.wire.listens(), "it is busy with the first");
    editing.happens(reveal("before"));
    editing.happens(EditorEvent::Channel(ChannelEvent::Closed));
    editing.happens(EditorEvent::Channel(ChannelEvent::Closed));
    editing.happens(reveal("after"));
    assert!(editing.asks().is_empty());
    assert_eq!(std::mem::take(&mut editing.took), [vec![reveal("first")]]);
    assert!(editing.asks().is_empty());
    assert_eq!(
        std::mem::take(&mut editing.took),
        [vec![
            EditorEvent::Channel(ChannelEvent::Closed),
            EditorEvent::Channel(ChannelEvent::Closed),
            reveal("after"),
        ]]
    );

    editing.asks();
    assert!(
        editing.holding.wire.listens(),
        "it took all that happened and waits for more"
    );
    editing.happens(EditorEvent::CommitCreation);
    assert!(!editing.holding.wire.listens());
    assert!(editing.answers().is_empty(), "it has yet to answer");
    assert_eq!(editing.took, [vec![EditorEvent::CommitCreation]]);
    assert_eq!(
        editing.creates(Ok(Uuid::from_bytes([9; 16]))),
        [EditorAnswer::Created(Ok(Uuid::from_bytes([9; 16])))]
    );
    assert!(
        editing.creates(Ok(Uuid::from_bytes([9; 16]))).is_empty(),
        "it was asked for one block"
    );
    assert!(editing.asks().is_empty(), "it answered what it was asked");
}
