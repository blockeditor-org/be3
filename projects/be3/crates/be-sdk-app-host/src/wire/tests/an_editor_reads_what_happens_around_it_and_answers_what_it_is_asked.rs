use super::*;

/// What happens while an editor is busy waits for it in one list, in order, a later event in
/// place of one it makes moot, but each dismissal kept; an editor asked to do something is heard
/// answering it once.
#[test]
fn an_editor_reads_what_happens_around_it_and_answers_what_it_is_asked() {
    let mut editing = Editing::open();
    assert!(!editing.wire.listens(INSTANCE));
    editing.happens(EditorEvent::ChildFocused(ChildId(1)));
    editing.happens(reveal("before"));
    editing.happens(EditorEvent::Dismiss);
    editing.happens(EditorEvent::Dismiss);
    editing.happens(EditorEvent::ChildFocused(ChildId(2)));
    editing.happens(reveal("after"));
    assert!(editing.asks().is_empty());
    assert_eq!(
        editing.took.take(),
        [vec![
            EditorEvent::Dismiss,
            EditorEvent::Dismiss,
            EditorEvent::ChildFocused(ChildId(2)),
            reveal("after"),
        ]]
    );

    editing.asks();
    assert!(
        editing.wire.listens(INSTANCE),
        "it took all that happened and waits for more"
    );
    editing.happens(EditorEvent::CommitCreation);
    assert!(!editing.wire.listens(INSTANCE));
    assert!(editing.answers().is_empty(), "it has yet to answer");
    assert_eq!(editing.took.take(), [vec![EditorEvent::CommitCreation]]);
    assert_eq!(
        editing.creates(Ok([9; 16])),
        [EditorAnswer::Created(Ok([9; 16]))]
    );
    assert!(
        editing.creates(Ok([9; 16])).is_empty(),
        "it was asked for one block"
    );
    assert!(editing.asks().is_empty(), "it answered what it was asked");
}
