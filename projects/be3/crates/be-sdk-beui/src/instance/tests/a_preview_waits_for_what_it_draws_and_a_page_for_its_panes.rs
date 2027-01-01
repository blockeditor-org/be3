use super::*;

#[test]
fn a_preview_waits_for_what_it_draws_and_a_page_for_its_panes() {
    let mut session = session::<LoadingRoot>(Uuid::from_u128(9));
    let shown = [
        (View::MAIN, 0),
        (View::dock(ViewId(1)), 1),
        (View::PREVIEW, 2),
    ];
    show_docked(&mut session, &shown, true);
    let update = hosted_tabs(&[1, 2], &[1], None);
    session.host().receive_dock_updates(vec![update]);
    show_docked(&mut session, &shown, true);
    let mut loading = || {
        let views = shown.map(|(view, _)| view.id);
        session.frame(&views);
        let frames = session.frame(&views);
        frames.iter().map(|frame| frame.loading).collect::<Vec<_>>()
    };
    let waits = WAITS.get().expect("the root is built");
    assert_eq!(loading(), [false, true, true]);
    waits.panes[0].set(false);
    assert_eq!(loading(), [false, true, true], "one pane still loads");
    waits.panes[1].set(false);
    assert_eq!(
        loading(),
        [false, false, true],
        "only a preview waits for its picture"
    );
    waits.picture.set(false);
    assert_eq!(loading(), [false, false, false]);
    waits.picture.set(true);
    assert_eq!(loading(), [false, false, true]);
    // What failed is said apart from it: a picture of that is shown, not waited for.
    waits.picture_fails.set(true);
    assert_eq!(loading(), [false, false, false]);
    let views = shown.map(|(view, _)| view.id);
    let failed = |session: &mut EditorSession| {
        let frames = session.frame(&views);
        frames.iter().map(|frame| frame.failed).collect::<Vec<_>>()
    };
    assert_eq!(failed(&mut session), [false, false, true]);
    waits.picture_fails.set(false);
    waits.picture.set(false);
    session.frame(&views);
    assert_eq!(failed(&mut session), [false, false, false]);
    // What has nothing to picture is drawn all the same, and said of the preview alone.
    waits.picture_empty.set(true);
    session.frame(&views);
    let frames = session.frame(&views);
    let empty = frames.iter().map(|frame| frame.empty).collect::<Vec<_>>();
    assert_eq!(empty, [false, false, true]);
}
