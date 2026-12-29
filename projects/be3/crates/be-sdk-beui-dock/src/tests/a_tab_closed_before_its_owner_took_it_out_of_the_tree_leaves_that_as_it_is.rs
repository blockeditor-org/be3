use super::*;
use beui::dock::DockSpecNode::{Pane, Split};

/// What a dock says of a closed tab and its tree are heard apart. Until the tree is without the
/// tab, the split that is in stands where the pane left alone beside it goes.
#[test]
fn a_tab_closed_before_its_owner_took_it_out_of_the_tree_leaves_that_as_it_is() {
    let one = |id: u64| Box::new(Pane(pane(&format!("pane {id}"), vec![tab(id)])));
    let split = |key: &str, direction, first, second| Split {
        key: key.to_owned(),
        direction,
        size: SplitSize::Fraction(0.5),
        first,
        second,
    };
    let beside = split("beside", beui::Direction::Horizontal, one(2), one(3));
    let whole = split("over", beui::Direction::Vertical, one(1), Box::new(beside));
    let tabs = [(1, "One"), (2, "Two"), (3, "Three")].map(|(tab, title)| declared(tab, title));
    let before = declaration(whole, tabs.to_vec());
    let after = split("over", beui::Direction::Vertical, one(1), one(3));
    let [first, _, third] = tabs;
    let after = declaration(after, vec![first, third]);

    let mut held = [child_tree(1, &[], 0, &before)];
    let (mut paths, mut names) = Default::default();
    let looked = looks(&before);
    let mut trees = Trees::new(&held, &looked, &mut paths, &mut names);
    let mut state = DockState::from_spec(&trees.spec(None));
    let was = trees.split(&state.spec());

    state.close(paths.tab(&DockTabPath::own(2)));
    let looked = looks(&after);
    let mut trees = Trees::new(&held, &looked, &mut paths, &mut names);
    let closed = trees.split(&state.spec());
    assert!(trees.changes(&was, &closed).is_empty());

    let two = held[0]
        .tree
        .nodes()
        .find(|node| node.kind == api::DockNodeKind::View(2));
    let two = two.expect("its owner has it still").clone();
    let tab = two.parent.expect("a view is in its tab").id;
    // The group its owner had around it stays without it.
    let left = DockTreeNode {
        id: DockNodeId::Own("left".to_owned()),
        ..held[0].tree.node(&tab).expect("it is there").clone()
    };
    held[0]
        .tree
        .change(vec![left], vec![two.id, tab])
        .expect("a tree without the tab");
    let mut trees = Trees::new(&held, &looked, &mut paths, &mut names);
    let now = trees.split(&state.spec());
    for (_, put, gone) in trees.changes(&closed, &now) {
        let changed = held[0].tree.change(put, gone);
        assert!(changed.is_ok(), "{changed:?}");
    }
    let mut trees = Trees::new(&held, &looked, &mut paths, &mut names);
    assert_eq!(trees.spec(Some(&state.spec())).main, state.spec().main);
}
