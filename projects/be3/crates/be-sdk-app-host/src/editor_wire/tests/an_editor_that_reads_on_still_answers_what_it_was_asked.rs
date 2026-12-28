use super::*;

/// An editor asked for something may read on before it answers. Whoever asked hears it refused
/// only once the editor can no longer answer: as it reads what happens no more.
#[test]
fn an_editor_that_reads_on_still_answers_what_it_was_asked() {
    let mut editing = Editing::open();
    editing.happens(EditorEvent::CommitCreation);
    assert!(editing.asks().is_empty());
    assert!(editing.asks().is_empty(), "it reads on");
    editing.happens(reveal("meanwhile"));
    assert!(editing.answers().is_empty());
    assert_eq!(
        editing.creates(Ok(Uuid::from_bytes([9; 16]))),
        [EditorAnswer::Created(Ok(Uuid::from_bytes([9; 16])))]
    );

    editing.happens(EditorEvent::CommitCreation);
    assert!(editing.asks().is_empty());
    let watch = editing.watch.take().expect("the editor reads what happens");
    assert_eq!(Rc::strong_count(&watch), 1);
    drop(watch);
    assert_eq!(
        editing.answers(),
        [EditorAnswer::Created(Err(be_sdk_api::Failure::Unavailable))]
    );
}
