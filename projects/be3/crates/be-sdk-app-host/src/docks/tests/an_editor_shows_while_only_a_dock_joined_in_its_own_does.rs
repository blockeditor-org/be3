use super::*;

/// As a workspace in a window of the desktop's, whose files wait behind a button while the canvas in
/// its one tab shows: one hidden paints nothing, nor does what it places.
#[test]
fn an_editor_shows_while_only_a_dock_joined_in_its_own_does() {
    let mut docks = nested();
    let shows = |docks: &mut Docks, visible: Vec<DockTabPath>| {
        host(
            docks,
            DockHold::Hosted(DockHosted {
                visible,
                ..hosted_by_root()
            }),
        );
        [OUTER, INNER].map(|instance| docks.shown(instance))
    };
    assert_eq!(shows(&mut docks, vec![path(&[], 1)]), [true, false]);
    let of_the_inner = vec![path(&[INNER_CHILD], 5)];
    assert_eq!(shows(&mut docks, of_the_inner), [true, true]);
    assert_eq!(shows(&mut docks, Vec::new()), [false, false]);
}
