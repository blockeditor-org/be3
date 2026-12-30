use super::*;
use beui::Direction;
use beui::dock::{DockLock, DockOutside, DockOutsidePlace};

fn split(key: &str, size: SplitSize, first: DockSpecNode, second: DockSpecNode) -> DockSpecNode {
    DockSpecNode::Split {
        key: key.to_owned(),
        direction: Direction::Horizontal,
        size,
        first: Box::new(first),
        second: Box::new(second),
    }
}

#[test]
fn a_docks_layout_is_its_tree_and_back() {
    let area = DockSpecPane {
        area: Some("panels".to_owned()),
        vertical: true,
        icons_only: true,
        sidebar: 220.0,
        ..pane("panels", vec![tab(1), tab(2)])
    };
    let group = |key: &str, kind, held| DockSpecEntry::Group {
        key: key.to_owned(),
        kind,
        root: Box::new(DockSpecNode::Pane(held)),
    };
    let pages = DockSpecPane {
        active: 1,
        bare: true,
        ..pane("in pages", vec![tab(11), tab(12), tab(13)])
    };
    let editors = DockSpecPane {
        active: 1,
        keep: true,
        ..pane(
            "editors",
            vec![
                group(
                    "loose",
                    DockGroupKind::Documents,
                    pane("in loose", vec![tab(3), tab(4)]),
                ),
                group("held", DockGroupKind::Pinned, pane("in held", vec![tab(5)])),
                group("pages", DockGroupKind::Pages, pages),
            ],
        )
    };
    let window = |key: &str, held: &[u64], hidden: bool| DockSpecWindow {
        key: key.to_owned(),
        opens: DockWindowOpening::At(Rect::from_min_size(pos2(4.0, 8.0), vec2(300.0, 200.0))),
        placed: hidden.then(|| "somewhere".to_owned()),
        hidden,
        root: Some(DockSpecNode::Pane(pane(
            &format!("in {key}"),
            held.iter().copied().map(tab).collect(),
        ))),
    };
    let spec = DockSpec {
        main: Some(split(
            "side",
            SplitSize::First(260.0),
            DockSpecNode::Pane(area),
            split(
                "below",
                SplitSize::Fraction(0.7),
                DockSpecNode::Pane(DockSpecPane {
                    keep: true,
                    hide_empty_bar: true,
                    ..pane("nothing", Vec::new())
                }),
                split(
                    "far",
                    SplitSize::Second(90.0),
                    DockSpecNode::Pane(editors),
                    DockSpecNode::Pane(DockSpecPane {
                        bare: true,
                        ..pane("stage", vec![tab(6)])
                    }),
                ),
            ),
        )),
        windows: vec![
            window("first", &[7, 10], false),
            window("second", &[8], true),
        ],
        together: vec![("loose".to_owned(), 0.3)],
        unlocked: vec![DockLock::Area("panels".to_owned())],
        outside: vec![DockOutside {
            tab: TabId::new(9),
            place: DockOutsidePlace::Pane {
                key: "1/made/4".to_owned(),
                index: 2,
            },
        }],
        ..DockSpec::default()
    };
    let keys: TabKeys = (1..=13)
        .map(|tab| (TabId::new(tab), format!("tab {tab}")))
        .collect();
    let state = DockState::from_spec(&spec);
    assert_eq!(state.together(), [("loose".to_owned(), 0.3)]);
    let empty = |key: &str| (key == "nothing").then_some(30);
    let (put, gone) = own_edit(&[], &keys, &keys, &state, true, &empty, &|_| None);
    assert_eq!(gone, []);
    let mut held = api::HeldTree::default();
    held.change(put, Vec::new()).expect("a dock is a tree");
    let held: Vec<DockTreeNode> = held.nodes().cloned().collect();
    assert_eq!(own_state(&held, &keys).spec(), state.spec());
    let same = own_edit(&held, &keys, &keys, &state, false, &empty, &|_| None);
    assert_eq!(same, (vec![], vec![]), "what it is already is no change");
}
