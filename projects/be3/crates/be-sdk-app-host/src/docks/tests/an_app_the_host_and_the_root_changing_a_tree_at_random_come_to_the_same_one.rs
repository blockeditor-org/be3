use std::collections::VecDeque;

use super::*;
use be_sdk_api::ChildDocks;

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

/// The app's end: the panels it has open, the first of which stays, each a tab of its pane wherever it was moved since.
struct App {
    owned: OwnedTree,
    open: Vec<String>,
}

impl App {
    fn declare(&mut self) -> Option<DockMessage> {
        let missing = |name: &&String| self.owned.node(&own(name)).is_none();
        let tab = DockNodeKind::Tab(DockTabHold::Locked);
        let put = (self.open.iter().filter(missing))
            .map(|name| {
                let last = DockNodePlace::At(u32::MAX);
                node(name, Some("pane"), last, tab.clone())
            })
            .collect();
        let gone = (self.owned.nodes())
            .filter(|held| matches!(held.kind, DockNodeKind::Tab(_)))
            .map(|held| held.id.clone())
            .filter(|id| !self.open.iter().any(|name| *id == own(name)))
            .collect();
        let edit = self
            .owned
            .change(put, gone)
            .expect("what it wants is a tree");
        edit.map(|edit| {
            DockMessage::Edit(DockInstanceEdit {
                instance: INNER,
                edit,
            })
        })
    }
}

/// The host is a holder to the app and an owner to the root, and what either says is on its way
/// as the other changes the same nodes.
#[test]
fn an_app_the_host_and_the_root_changing_a_tree_at_random_come_to_the_same_one() {
    let mut crossed = 0;
    for seed in 0..60 {
        let mut random = Random(seed);
        let mut docks = nested();
        let mut app = App {
            owned: OwnedTree::default(),
            open: vec!["five".to_owned()],
        };
        app.owned.change(tree(&INNER_TABS), Vec::new()).unwrap();
        let mut root = ChildDocks::default();
        docks
            .take("shell")
            .into_iter()
            .for_each(|(_, told)| root.hear(told));
        docks.take("inner");
        let shown = root.trees(OUTER_CHILD)[1].joined.tree;
        let (mut to_app, mut to_root) = (VecDeque::new(), VecDeque::new());
        let (mut from_app, mut from_root) = (VecDeque::new(), VecDeque::new());
        for step in 0..120 {
            match random.below(7) {
                0 => {
                    app.open.push(format!("panel {step}"));
                    from_app.extend(app.declare());
                }
                1 if app.open.len() > 1 => {
                    let closing = 1 + random.below(app.open.len() - 1);
                    app.open.remove(closing);
                    from_app.extend(app.declare());
                }
                2 | 3 => {
                    let held = &root.trees(OUTER_CHILD)[1].tree;
                    let tabs: Vec<DockTreeNode> = (held.nodes())
                        .filter(|held| matches!(held.kind, DockNodeKind::Tab(_)))
                        .cloned()
                        .collect();
                    let moved = DockTreeNode {
                        parent: Some(DockParent {
                            up: random.below(2) as u32,
                            id: own("pane"),
                        }),
                        place: DockNodePlace::At(random.below(4) as u32),
                        ..tabs[random.below(tabs.len())].clone()
                    };
                    root.change(shown, vec![moved], Vec::new()).unwrap();
                    from_root.extend(root.take_messages(ROOT));
                }
                way => {
                    crossed += usize::from(!to_app.is_empty() && !from_app.is_empty());
                    let ways = (&mut to_app, &mut to_root, &mut from_app, &mut from_root);
                    pass(way, &mut docks, &mut app, &mut root, ways);
                }
            }
        }
        while [to_app.len(), to_root.len(), from_app.len(), from_root.len()] != [0; 4] {
            for way in 4..7 {
                let ways = (&mut to_app, &mut to_root, &mut from_app, &mut from_root);
                pass(way, &mut docks, &mut app, &mut root, ways);
            }
        }
        let nodes = |held: &mut dyn Iterator<Item = &DockTreeNode>| -> Vec<DockTreeNode> {
            held.cloned().collect()
        };
        let hosts = nodes(&mut docks.trees[&INNER].nodes());
        assert_eq!(nodes(&mut app.owned.nodes()), hosts, "seed {seed}");
        let shows = &root.trees(OUTER_CHILD)[1].tree;
        assert_eq!(nodes(&mut shows.nodes()), hosts, "seed {seed}");
        for name in &app.open {
            assert!(shows.node(&own(name)).is_some(), "seed {seed}: {name}");
        }
    }
    assert!(crossed > 20, "they cross: {crossed}");
}

type Ways<'a> = (
    &'a mut VecDeque<DockUpdate>,
    &'a mut VecDeque<DockUpdate>,
    &'a mut VecDeque<DockMessage>,
    &'a mut VecDeque<DockMessage>,
);

/// One thing on its way arrives: at the app, at the root, or at the host from either.
fn pass(
    way: usize,
    docks: &mut Docks,
    app: &mut App,
    root: &mut ChildDocks,
    (to_app, to_root, from_app, from_root): Ways,
) {
    match way {
        4 => {
            if let Some(DockUpdate::Edit(edit)) = to_app.pop_front() {
                app.owned.hear(&edit).expect("the host's edit stands");
                from_app.extend(app.declare());
            }
        }
        5 => to_root
            .pop_front()
            .into_iter()
            .for_each(|told| root.hear(told)),
        _ => {
            if let Some(said) = from_app.pop_front() {
                docks.heard("inner", vec![said]);
            }
            if let Some(said) = from_root.pop_front() {
                docks.heard("shell", vec![said]);
            }
        }
    }
    to_app.extend(docks.take("inner").into_iter().map(|(_, told)| told));
    to_root.extend(docks.take("shell").into_iter().map(|(_, told)| told));
}
