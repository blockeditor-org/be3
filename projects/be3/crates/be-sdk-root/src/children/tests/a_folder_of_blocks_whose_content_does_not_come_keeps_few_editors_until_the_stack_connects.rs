use super::*;

/// The blocks whose previews have an editor open.
fn drawing(children: &[Child]) -> Vec<u64> {
    children
        .iter()
        .filter(|child| thumbnails::rendering(&child.editor))
        .map(|child| child.placement.child.0)
        .collect()
}

#[test]
fn a_folder_of_blocks_whose_content_does_not_come_keeps_few_editors_until_the_stack_connects() {
    let most = thumbnails::RENDERS_AT_ONCE + thumbnails::LATE_AT_ONCE;
    let children: Vec<Child> = (1..=100).map(queued).collect();
    let mut now = Duration::ZERO;
    for _ in 0..60 {
        while thumbnails::start_next(now).is_some() {}
        assert!(drawing(&children).len() <= most);
        now += thumbnails::RENDER_TIMEOUT + Duration::from_millis(1);
        for child in &children {
            assert!(!thumbnails::gave_up(&child.editor, now, true));
        }
    }
    assert!(thumbnails::start_next(now).is_none(), "each had its turn");
    assert!(
        !thumbnails::any_drawn(),
        "and none is tried again by itself"
    );
    assert_eq!(drawing(&children), vec![99, 100], "the last wait on");
    assert!(!thumbnails::failed([1; 16], &[1]));

    // Placed live, one that gave up its editor is opened, as any that shows a picture is.
    assert!(thumbnails::pictured(&children[0].editor));

    // Connected again, all are asked for again, those that waited on too: they read it offline.
    thumbnails::connected(true);
    thumbnails::connected(false);
    assert!(thumbnails::connected(true));
    assert!(!thumbnails::connected(true), "once each time it connects");
    let connections = thumbnails::connections();
    for child in &children {
        assert!(matches!(
            &*child.editor.thumbnail.borrow(),
            thumbnails::Thumb::Late { connections: seen, .. } if *seen < connections
        ));
    }
}
