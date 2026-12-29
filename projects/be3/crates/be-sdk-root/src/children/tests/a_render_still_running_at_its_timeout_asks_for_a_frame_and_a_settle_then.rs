use super::*;

/// Nothing else may ask for a frame while two renders that never end hold the queue.
#[test]
fn a_render_still_running_at_its_timeout_asks_for_a_frame_and_a_settle_then() {
    let second = Duration::from_secs(1);
    assert_eq!(gives_up_next(), None);
    thumbnails::due(second);
    let children: Vec<Child> = (1..=3).map(queued).collect();
    assert!(thumbnails::start_next(second).is_some());
    assert!(thumbnails::start_next(second * 2).is_some());
    for (child, runs) in children.iter().zip([second, second * 2]) {
        assert!(!thumbnails::gave_up(
            &child.editor,
            runs,
            thumbnails::Progress::Loaded
        ));
    }
    let first = second + thumbnails::RENDER_TIMEOUT;
    assert_eq!(gives_up_next(), Some(first));

    // Until then the settles that stand go on standing.
    let before = crate::changes::changes();
    thumbnails::due(first - Duration::from_millis(1));
    assert_eq!(crate::changes::changes(), before);
    thumbnails::due(first);
    assert!(crate::changes::changes() > before);
    assert_eq!(gives_up_next(), Some(first + second), "the next one's");

    assert!(thumbnails::gave_up(
        &children[0].editor,
        first,
        thumbnails::Progress::Loaded
    ));
    assert!(thumbnails::start_next(first).is_some(), "the third's turn");
}
