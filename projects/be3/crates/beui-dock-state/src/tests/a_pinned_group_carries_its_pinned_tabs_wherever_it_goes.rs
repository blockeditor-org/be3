use super::*;

#[test]
fn a_pinned_group_carries_its_pinned_tabs_wherever_it_goes() {
    let (mut state, _, group) = beside_a_pinned_group(&[10, 11]);

    state.drop_entry(
        Entry::Group(group),
        DockDrop::Window {
            pos: Pos2::new(40.0, 40.0),
        },
    );

    let window = state.windows()[0];
    assert_eq!(
        state.surface_tabs(window),
        vec![TabId::new(10), TabId::new(11)]
    );
    assert!(state.is_tab_locked(TabId::new(10)));
}
