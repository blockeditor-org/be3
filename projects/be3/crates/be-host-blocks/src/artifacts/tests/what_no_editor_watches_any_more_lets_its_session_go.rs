use super::*;

fn watcher(app: &str, instance: u64) -> Watcher {
    (app.to_owned(), EditorInstanceId(instance))
}

/// The blocks watched are those some editor watches; one none watches any more, as an editor
/// says it watches others or closes, lets its session go.
#[test]
fn what_no_editor_watches_any_more_lets_its_session_go() {
    let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let mut artifacts = Artifacts::<&str>::default();
    assert_eq!(
        artifacts.hear([
            (watcher("be3.text", 1), vec![a]),
            (watcher("be3.canvas", 2), vec![a, b]),
        ]),
        Vec::<Uuid>::new()
    );
    assert_eq!(artifacts.watched(), [a, b]);
    artifacts.put_session(a, "a's");
    artifacts.put_session(b, "b's");

    assert_eq!(
        artifacts.hear([(watcher("be3.canvas", 2), vec![a])]),
        vec![b],
        "b, which the canvas no longer watches, goes"
    );
    assert!(artifacts.session_mut(b).is_none());
    assert_eq!(
        artifacts.closed(watcher("be3.text", 1)),
        Vec::<Uuid>::new(),
        "the canvas still watches a"
    );
    assert_eq!(artifacts.closed(watcher("be3.canvas", 2)), vec![a]);
    assert!(artifacts.session_mut(a).is_none());
    assert_eq!(artifacts.watchers().count(), 0);
}
