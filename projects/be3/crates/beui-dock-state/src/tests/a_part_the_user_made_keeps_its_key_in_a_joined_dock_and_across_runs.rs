use super::*;
use crate::{DockMapping, is_made};

#[test]
fn a_part_the_user_made_keeps_its_key_in_a_joined_dock_and_across_runs() {
    let mut inner = DockState::default();
    inner.reconcile(&spec(pane("main", &[1, 2, 3])));
    let leaf = leaf_of(&inner, 1);
    let side = Side::Below;
    inner.drop_tab(TabId::new(2), DockDrop::Split { leaf, side });
    let key_of = |state: &DockState, tab| {
        let key = state.pane_key(leaf_of(state, tab));
        key.expect("every pane has a key").to_owned()
    };
    let made = key_of(&inner, 2);
    assert!(is_made(&made), "{made} is no declared pane's");
    assert!(!is_made(&key_of(&inner, 1)));

    let again = DockState::from_spec(&inner.spec());
    assert_eq!(key_of(&again, 2), made, "it is the same one the next run");

    let mut outer = DockState::default();
    let main = DockSpecNode::Pane(DockSpecPane {
        entries: vec![DockSpecEntry::Group {
            key: "joined:9".to_owned(),
            pinned: true,
            root: Box::new(pane("joined:9/main", &[1, 2, 3])),
        }],
        ..pane_spec("main")
    });
    outer.reconcile(&spec(main));
    let group = outer.find_group("joined:9").expect("the dock is joined");
    outer.graft(
        group,
        &again,
        &DockMapping {
            tab: &Some,
            key: &|key| Some(format!("joined:9/{key}")),
            group: &|_| None,
            pane: None,
        },
    );
    assert_eq!(key_of(&outer, 2), format!("joined:9/{made}"));
    let side = Side::Right;
    let leaf = leaf_of(&outer, 1);
    outer.drop_tab(TabId::new(3), DockDrop::Split { leaf, side });
    let later = key_of(&outer, 3);
    assert!(
        is_made(&later) && !key_of(&outer, 2).ends_with(&later),
        "{later} is new"
    );
}
