use super::*;

/// What an editor said it watches before it closed may arrive after: it is not taken, so its
/// exporter does not go on making the artifact; once heard past, the editor may watch again.
#[test]
fn a_watch_said_before_its_editor_closed_is_not_taken() {
    let block = Uuid::from_u128(1);
    let watcher: Watcher = ("be3.text".to_owned(), EditorInstanceId(1));
    let mut artifacts = Artifacts::<()>::default();
    artifacts.closed(watcher.clone());
    artifacts.hear([(watcher.clone(), vec![block])]);
    assert!(!artifacts.watches(&watcher));
    assert!(artifacts.watched().is_empty());

    artifacts.hear([(watcher.clone(), vec![block])]);
    assert!(artifacts.watches(&watcher), "a new run of it watches again");
}
