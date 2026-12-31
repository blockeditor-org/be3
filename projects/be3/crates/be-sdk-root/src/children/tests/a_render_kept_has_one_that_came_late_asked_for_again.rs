use super::*;

/// On a slow link content does come, only not in time.
#[test]
fn a_render_kept_has_one_that_came_late_asked_for_again() {
    thumbnails::connected(true);
    let children: Vec<Child> = (1..=8).map(queued).collect();
    let again = || -> Vec<u64> {
        let again = children.iter().filter(|child| {
            let thumb = child.editor.thumbnail.borrow();
            matches!(&*thumb, thumbnails::Thumb::Late { again: true, .. })
        });
        again.map(|child| child.placement.child.0).collect()
    };
    let mut now = Duration::ZERO;
    for _ in 0..4 {
        while thumbnails::start_next(now).is_some() {}
        for child in &children {
            thumbnails::gave_up(&child.editor, now, thumbnails::Progress::Loading);
        }
        now += thumbnails::RENDER_TIMEOUT;
        for child in &children {
            thumbnails::gave_up(&child.editor, now, thumbnails::Progress::Loading);
        }
    }
    assert!(again().is_empty());

    assert!(thumbnails::kept_as(
        &children[6].editor,
        Some(picture((384.0, 384.0)))
    ));
    assert_eq!(again(), [1], "the first that came late");
    assert!(thumbnails::kept_as(&children[7].editor, None));
    assert_eq!(again(), [1], "one that failed has none tried again");
}
