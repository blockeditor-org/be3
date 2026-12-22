use super::*;

/// Whoever asked an editor for something hears it refused rather than wait on one that never
/// answers: once the editor asks for what happens next, or reads what happens no more.
#[test]
fn an_editor_that_goes_on_without_answering_refused() {
    let refused = [EditorAnswer::Created(Err(be_sdk_api::Failure::Unavailable))];
    let mut editing = Editing::open();
    editing.happens(EditorEvent::CommitCreation);
    assert!(editing.asks().is_empty(), "it has yet to answer");
    assert_eq!(editing.asks(), refused);
    assert!(editing.creates(Ok([9; 16])).is_empty(), "too late");

    let mut editing = Editing::open();
    editing.happens(EditorEvent::CommitCreation);
    let watch = Rc::downgrade(&editing.watch);
    editing.watch = editing.guest.enter(|| {
        Rc::new(with_parent(editing.editor, || {
            EditorEventsWatch::new(EditorInstanceId(9))
        }))
    });
    assert!(watch.upgrade().is_none());
    assert_eq!(editing.answers(), refused);
}
