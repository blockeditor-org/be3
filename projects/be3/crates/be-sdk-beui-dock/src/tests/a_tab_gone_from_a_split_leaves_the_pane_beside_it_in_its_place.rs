use super::*;
use beui::dock::DockSpecNode::{Pane, Split};

/// The root took a closed tab out of the tree with its pane, and left the split that was in.
#[test]
fn a_tab_gone_from_a_split_leaves_the_pane_beside_it_in_its_place() {
    let side = |key: &str, id: u64| {
        Box::new(Split {
            key: format!("{key}/split"),
            direction: beui::Direction::Horizontal,
            size: SplitSize::Fraction(0.5),
            first: Box::new(Pane(pane(&format!("{key}/first"), vec![tab(id)]))),
            second: Box::new(Pane(pane(&format!("{key}/second"), vec![tab(id + 1)]))),
        })
    };
    let main = Split {
        key: "main".to_owned(),
        direction: beui::Direction::Vertical,
        size: SplitSize::Fraction(0.5),
        first: side("one", 1),
        second: side("other", 3),
    };
    let spec = DockSpec {
        main: Some(main),
        ..DockSpec::default()
    };
    let keys = |tabs: &[u64]| -> TabKeys {
        let keys = tabs.iter().map(|tab| (TabId::new(*tab), tab.to_string()));
        keys.collect()
    };
    let (was, now) = (keys(&[1, 2, 3, 4]), keys(&[1, 3, 4]));
    let none = |_: &str| None;
    let mut tree = api::OwnedTree::default();
    let state = DockState::from_spec(&spec);
    let (put, gone) = own_edit(&[], &TabKeys::default(), &was, &state, true, &none, &|_| {
        None
    });
    tree.change(put, gone).expect("it is a tree");
    let own = |name: &str| DockNodeId::Own(name.to_owned());
    let closed = vec![own("view:2"), own("pane:one/second"), tab_node("2")];
    tree.change(Vec::new(), closed)
        .expect("it is a tree without the tab");

    let held: Vec<DockTreeNode> = tree.nodes().cloned().collect();
    let state = own_state(&held, &now);
    let (put, gone) = own_edit(&held, &was, &now, &state, false, &none, &|_| None);
    tree.change(put, gone).expect("it is a tree still");
    let held: Vec<DockTreeNode> = tree.nodes().cloned().collect();
    assert_eq!(own_state(&held, &now), state);
    assert!(own_edit(&held, &now, &now, &state, false, &none, &|_| None) == (vec![], vec![]));
}
