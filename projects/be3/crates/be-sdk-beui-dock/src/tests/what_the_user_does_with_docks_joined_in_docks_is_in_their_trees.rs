use super::*;
use beui::dock::{DockDrop, Entry, LeafId, Side};

struct Random(u64);

impl Random {
    fn below(&mut self, end: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        ((self.0 >> 33) as usize) % end
    }
}

const NESTED: ChildId = ChildId(9);
const DEEPER: ChildId = ChildId(10);

/// Three docks, each joined in place of a tab of the one before, whose parts are called the same.
fn docks() -> [(Vec<ChildId>, u64, DockDeclaration); 3] {
    let dock = |first: u64| {
        let side = pane("side", vec![tab(first), tab(first + 1)]);
        let main = pane("main", vec![tab(first + 2), tab(first + 3)]);
        let root = DockSpecNode::Split {
            key: "both".to_owned(),
            direction: beui::Direction::Horizontal,
            size: SplitSize::First(200.0),
            first: Box::new(DockSpecNode::Pane(side)),
            second: Box::new(DockSpecNode::Pane(main)),
        };
        let tabs = ["a", "b", "c", "d"].into_iter().zip(first..);
        let tabs = tabs.map(|(title, tab)| declared(tab, title)).collect();
        declaration(root, tabs)
    };
    [
        (vec![], 0, dock(10)),
        (vec![NESTED], 13, dock(20)),
        (vec![NESTED, DEEPER], 23, dock(30)),
    ]
}

fn act(state: &mut DockState, random: &mut Random) {
    let leaves: Vec<LeafId> = (state.surfaces().into_iter())
        .flat_map(|surface| state.leaves(surface))
        .collect();
    let nested: Vec<LeafId> = leaves
        .iter()
        .flat_map(|leaf| state.entries(*leaf))
        .filter_map(Entry::group)
        .flat_map(|group| state.tree_leaves(beui::dock::Tree::Group(group)))
        .collect();
    let leaves = [leaves, nested].concat();
    let leaf = leaves[random.below(leaves.len())];
    let onto = leaves[random.below(leaves.len())];
    let entries = state.entries(leaf);
    if entries.is_empty() {
        return;
    }
    let entry = entries[random.below(entries.len())];
    let to = match random.below(7) {
        0 => DockDrop::Window {
            pos: pos2(random.below(300) as f32, 40.0),
        },
        1 => DockDrop::Split {
            leaf: onto,
            side: [Side::Left, Side::Below][random.below(2)],
        },
        2 => match state.entries(onto).first() {
            Some(first) => DockDrop::Group {
                leaf: onto,
                onto: *first,
            },
            None => return,
        },
        3 => {
            for group in entries.into_iter().filter_map(Entry::group) {
                let key = state.group_key(group).unwrap_or_default().to_owned();
                let lock = beui::dock::DockLock::Group(key);
                state.set_locked(lock, random.below(2) == 0);
            }
            return;
        }
        4 => return state.set_active_index(leaf, random.below(entries.len())),
        5 => match state.entries(onto).first() {
            Some(first) => DockDrop::Within {
                leaf: onto,
                onto: *first,
                side: [Side::Left, Side::Below][random.below(2)],
            },
            None => return,
        },
        _ => DockDrop::Tab {
            leaf: onto,
            index: random.below(3),
        },
    };
    // A pane beside an emptied one leaves that, which holds nothing to be a node for.
    let beside_none = matches!(to, DockDrop::Split { .. }) && state.entries(onto).is_empty();
    if state.admits(entry, to) && !beside_none {
        state.drop_entry(entry, to);
    }
}

#[test]
fn what_the_user_does_with_docks_joined_in_docks_is_in_their_trees() {
    let docks = docks();
    let mut both = looks(&docks[2].2);
    for (via, host, dock) in [(DEEPER, 23, &docks[1].2), (NESTED, 13, &docks[0].2)] {
        let mut outer = looks(dock);
        assert!(outer.splice(host, via, "within", &both, None));
        both = outer;
    }
    for seed in 0..40 {
        let mut random = Random(seed);
        let mut trees: Vec<ChildTree> = (docks.iter().enumerate())
            .map(|(at, (owner, tab, dock))| child_tree(at as u64 + 1, owner, *tab, dock))
            .collect();
        let mut paths = Paths::default();
        let mut names = Names::default();
        let mut made = Trees::new(&trees, &both, &mut paths, &mut names);
        let mut state = DockState::from_spec(&made.spec(None));
        assert_eq!(state.all_tabs().len(), 10, "each tab but the two joined in");
        let mut split = made.split(&state.spec());
        let all = trees.iter().flat_map(|held| held.tree.nodes());
        let all = all.filter(|node| matches!(node.kind, api::DockNodeKind::View(_)));
        let all = all.count();
        for step in 0..25 {
            act(&mut state, &mut random);
            let now = state.spec();
            let mut made = Trees::new(&trees, &both, &mut paths, &mut names);
            let next = made.split(&now);
            let changes = made.changes(&split, &next);
            split = next;
            for (tree, put, gone) in changes {
                let held = trees.iter_mut().find(|held| held.joined.tree == tree);
                let held = &mut held.expect("it is one of them").tree;
                let changed = held.change(put, gone);
                assert!(changed.is_ok(), "seed {seed}, step {step}: {changed:?}");
            }
            let views = trees.iter().flat_map(|held| held.tree.nodes());
            let views = views.filter(|node| matches!(node.kind, api::DockNodeKind::View(_)));
            assert_eq!(views.count(), all, "seed {seed}, step {step}");
            let mut again = Trees::new(&trees, &both, &mut paths, &mut names);
            let again = DockState::from_spec(&again.spec(Some(&now))).spec();
            assert_eq!(again.main, now.main, "seed {seed}, step {step}");
            assert_eq!(again.windows, now.windows, "seed {seed}, step {step}");
        }
    }
}
