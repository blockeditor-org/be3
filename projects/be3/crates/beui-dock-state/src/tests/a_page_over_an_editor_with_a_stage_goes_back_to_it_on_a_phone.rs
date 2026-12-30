use super::*;

/// The dock of document 1 has a pane beside its stage; a page lies over one in the stage, and both
/// are in one compact tree.
#[test]
fn a_page_over_an_editor_with_a_stage_goes_back_to_it_on_a_phone() {
    let staged = |tabs: &[u64]| {
        DockSpecNode::Pane(DockSpecPane {
            bare: true,
            ..match pane("stage", tabs) {
                DockSpecNode::Pane(pane) => pane,
                other => panic!("a pane, not {other:?}"),
            }
        })
    };
    let root = |tabs: &[u64]| DockSpecNode::Split {
        direction: Direction::Horizontal,
        key: "root".to_owned(),
        size: SplitSize::Fraction(0.5),
        first: Box::new(staged(tabs)),
        second: Box::new(pane("panels", &[7])),
    };
    let mut state = DockState::default();
    state.reconcile(&spec(root(&[1])));
    let mut over = spec(root(&[1, 5]));
    over.opens_in = [(TabId::new(5), DockOpensIn::Over(TabId::new(1)))].into();
    state.reconcile(&over);
    let [stage, page] = [1, 5].map(TabId::new);
    assert_eq!(state.pages_beneath(page), [stage]);
    assert!(state.compact_tree_of(page).is_some());
    assert_eq!(state.compact_tree_of(page), state.compact_tree_of(stage));
    let step = Some(DockStep {
        from: stage,
        to: page,
    });
    assert_eq!(state.back_from(page, DockMode::Stacked), step);
}
