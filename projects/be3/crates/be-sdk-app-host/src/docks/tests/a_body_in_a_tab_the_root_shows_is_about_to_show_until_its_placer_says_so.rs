use super::*;

/// A body the outermost instance places in a tab that shows is about to, before that instance's app
/// says so of the child it is of.
#[test]
fn a_body_in_a_tab_the_root_shows_is_about_to_show_until_its_placer_says_so() {
    let mut docks = nested();
    docks.set_outermost(ROOT);
    let own = declaration("shell", &[(100, "files"), (101, "notes")]);
    docks.heard("shell", vec![declare(ROOT, Some(own))]);
    let show = |docks: &mut Docks, tab: u64| {
        let mut hosted = hosted_by_root();
        hosted.visible = vec![path(&[], tab)];
        docks.hear_outermost(vec![DockMessage::Host(DockChildHosted {
            child: DockChild {
                instance: ROOT,
                child: OUTERMOST,
            },
            hold: DockHold::Hosted(hosted),
            seen: 1,
        })]);
    };
    let body = |docks: &Docks| docks.resolve(ROOT, &path(&[OUTER_CHILD], 1)).is_some();
    let soon = |docks: &Docks| docks.shows_soon(ROOT, ViewId(100));

    show(&mut docks, 100);
    assert!(soon(&docks) && !body(&docks), "its app has yet to say so");
    assert!(
        !docks.shows_soon(OUTER, ViewId(100)),
        "of its own tabs alone"
    );
    host(&mut docks, DockHold::Hosted(hosted_by_root()));
    assert!(soon(&docks) && body(&docks));

    let mut hidden = hosted_by_root();
    hidden.visible = Vec::new();
    host(&mut docks, DockHold::Hosted(hidden));
    show(&mut docks, 101);
    assert!(!soon(&docks) && !body(&docks), "hidden with its tab");
    show(&mut docks, 100);
    assert!(soon(&docks) && !body(&docks), "about to show again");
}
