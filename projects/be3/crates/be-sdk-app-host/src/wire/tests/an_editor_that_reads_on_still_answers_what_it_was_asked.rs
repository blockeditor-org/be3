use super::*;

/// An editor asked for something may read on before it answers. Whoever asked hears it refused
/// only once the editor can no longer answer: as it reads what happens no more.
#[test]
fn an_editor_that_reads_on_still_answers_what_it_was_asked() {
    let mut editing = Editing::open();
    editing.happens(EditorEvent::CommitCreation);
    assert!(editing.asks().is_empty());
    assert!(editing.asks().is_empty(), "it reads on");
    editing.happens(EditorEvent::Dismiss);
    assert!(editing.answers().is_empty());
    assert_eq!(
        editing.creates(Ok([9; 16])),
        [EditorAnswer::Created(Ok([9; 16]))]
    );

    editing.happens(EditorEvent::CommitCreation);
    assert!(editing.asks().is_empty());
    let watch = Rc::downgrade(&editing.watch);
    editing.watch = editing.guest.enter(|| {
        Rc::new(with_parent(editing.editor, || {
            EditorEventsWatch::new(EditorInstanceId(9))
        }))
    });
    assert!(watch.upgrade().is_none());
    assert_eq!(
        editing.answers(),
        [EditorAnswer::Created(Err(be_sdk_api::Failure::Unavailable))]
    );
}
