use super::*;
use crate::joined_key;

/// A tab taken beside its locked area stays there as the layout is put back after a restart, though
/// a dock had joined at it as the layout was read.
#[test]
fn a_tab_hosting_a_dock_keeps_its_home_in_the_spec() {
    let hosting = TabId::new(2);
    let declared = spec(locked("editors", &[2, 3]));
    let mut state = DockState::default();
    state.reconcile(&declared);
    state.host_group(
        hosting,
        &joined_key(hosting),
        &pane("joined:2/text", &[10]),
        None,
    );
    let home = Some(DockHome::Area("editors".to_owned()));

    let mut read = DockState::from_spec(&state.spec());
    assert_eq!(read.home(hosting), home);

    let group = read.hosted_by(hosting).expect("the dock is joined");
    read.unhost_group(group, hosting);
    assert_eq!(
        read.home(hosting),
        home,
        "and has it once the dock's own is all that is left"
    );
}
