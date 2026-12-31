use super::*;

fn rendering(children: &[Child]) -> Vec<u64> {
    children
        .iter()
        .filter(|child| thumbnails::rendering(&child.editor))
        .map(|child| child.placement.child.0)
        .collect()
}

#[test]
fn at_most_renders_at_once_thumbnails_are_drawn_at_a_time() {
    assert_eq!(thumbnails::RENDERS_AT_ONCE, 2);
    let mut children: Vec<Child> = (1..=5).map(queued).collect();

    // In the order asked, only as many as may run at once start.
    let second = Duration::from_secs(1);
    while thumbnails::start_next(second).is_some() {}
    assert_eq!(rendering(&children), vec![1, 2]);
    assert_eq!(thumbnails::running(), 2);

    // A place that goes drops its editor and its turn: the tile placed no longer (3) never
    // starts, and the render that went (1) frees its place for the next waiting (4).
    children.retain(|child| ![1, 3].contains(&child.placement.child.0));
    assert_eq!(thumbnails::running(), 1);
    while thumbnails::start_next(second).is_some() {}
    assert_eq!(rendering(&children), vec![2, 4]);
    assert_eq!(thumbnails::running(), 2);

    for child in &children {
        assert!(!thumbnails::gave_up(
            &child.editor,
            second,
            thumbnails::Progress::Loaded
        ));
    }

    // By the frame clock, a render past its timeout gives up, though its app was asked for its
    // picture and never answered, ending for the next settle to close its editor; one started
    // later runs on.
    if let thumbnails::Thumb::Rendering { keeping, .. } =
        &mut *children[0].editor.thumbnail.borrow_mut()
    {
        *keeping = true;
    }
    let late = second + thumbnails::RENDER_TIMEOUT;
    assert!(!thumbnails::gave_up(
        &children[0].editor,
        late - Duration::from_millis(1),
        thumbnails::Progress::Loaded
    ));
    assert!(thumbnails::gave_up(
        &children[0].editor,
        late,
        thumbnails::Progress::Loaded
    ));
    assert!(matches!(
        &*children[0].editor.thumbnail.borrow(),
        thumbnails::Thumb::Rendered { kept: None, .. }
    ));
    assert_eq!(thumbnails::running(), 1);
    assert!(
        !thumbnails::kept_as(&children[0].editor, Some(picture((384.0, 384.0)))),
        "a late answer keeps nothing"
    );
    // Remembered, so its block is not drawn again from the same content, but is once it changes.
    assert!(thumbnails::failed(Uuid::from_bytes([2; 16]), &[2]));
    assert!(!thumbnails::failed(Uuid::from_bytes([2; 16]), &[3]));
    assert!(!thumbnails::failed(Uuid::from_bytes([4; 16]), &[4]));
    while thumbnails::start_next(late).is_some() {}
    assert_eq!(rendering(&children), vec![4, 5]);
    assert!(!thumbnails::gave_up(
        &children[2].editor,
        late,
        thumbnails::Progress::Loaded
    ));
    assert_eq!(thumbnails::running(), 2);

    // Only so many failures are remembered: past the most, those before are let go.
    for count in 0..thumbnails::MOST_FAILED as u64 {
        thumbnails::remember_failed(Uuid::from_bytes([9; 16]), count.to_le_bytes().to_vec());
    }
    assert!(thumbnails::failed_count() <= thumbnails::MOST_FAILED);
    assert!(thumbnails::failed(
        Uuid::from_bytes([9; 16]),
        &(thumbnails::MOST_FAILED as u64 - 1).to_le_bytes()
    ));
}
