use super::*;

/// Two canvases drawn at once wait for the previews in them: were those to wait for the canvases'
/// turns, none would ever end.
#[test]
fn what_a_render_shows_inside_it_is_drawn_in_turns_of_its_own() {
    let children: Vec<Child> = (1..=8).map(queued).collect();
    for (child, lane) in children.iter().zip([0, 0, 0, 1, 1, 1, 2, 2]) {
        child.editor.lane.set(lane);
    }
    let rendering = || -> Vec<u64> {
        let drawn = children
            .iter()
            .filter(|child| thumbnails::rendering(&child.editor));
        drawn.map(|child| child.placement.child.0).collect()
    };
    while thumbnails::start_next(Duration::ZERO).is_some() {}
    assert_eq!(rendering(), [1, 2, 4, 5, 7, 8]);

    // As one ends, the next in its own line starts.
    assert!(thumbnails::kept_as(
        &children[3].editor,
        Some(picture((384.0, 384.0)))
    ));
    while thumbnails::start_next(Duration::ZERO).is_some() {}
    assert_eq!(rendering(), [1, 2, 5, 6, 7, 8]);
}
