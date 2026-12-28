use super::*;

#[test]
fn a_page_left_loading_leaves_the_view_of_another_done() {
    let mut session = session::<LoadingRoot>(Uuid::from_u128(9));
    let [one, two] = [1, 2].map(|tab| (View::dock(ViewId(tab)), tab));
    let mut loading = |shown: &[(View, u64)], visible: &[u64]| {
        show_docked(&mut session, &[&[(View::MAIN, 0)], shown].concat(), true);
        (session.host()).receive_dock_updates(vec![hosted_tabs(&[1, 2], visible, None)]);
        let views: Vec<_> = shown.iter().map(|(view, _)| view.id).collect();
        let views = [&[ViewId::MAIN], &*views].concat();
        session.frame(&views);
        let frames = session.frame(&views);
        frames.iter().map(|frame| frame.loading).collect::<Vec<_>>()
    };
    assert_eq!(loading(&[one], &[1]), [false, true], "the page waits");
    assert_eq!(
        loading(&[one, two], &[1, 2]),
        [false, true, false],
        "the page beside it does not"
    );
    assert_eq!(
        loading(&[two], &[2]),
        [false, false],
        "one out of sight leaves the others done"
    );
}
