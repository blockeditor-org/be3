use super::*;

/// Document 1 has a dock of its own, with a stage, 10, and a panel, 11, which has the focus. 2 was
/// shown between the two.
#[test]
fn a_panel_counts_as_its_editor_for_the_switch() {
    let [document, other, stage, panel] = [1, 2, 10, 11].map(TabId::new);
    let mut state = DockState::default();
    state.reconcile(&spec(pane("editors", &[1, 2])));
    let mut bare = pane("joined:1/stage", &[10]);
    if let DockSpecNode::Pane(pane) = &mut bare {
        pane.bare = true;
    }
    let beside = pane("joined:1/panel", &[11]);
    let own = split("joined:1/split", Direction::Horizontal, 0.7, bare, beside);
    state
        .host_group(document, &crate::joined_key(document), &own, None)
        .expect("its dock joins");
    for shown in [stage, other, panel] {
        state.show(shown);
    }

    state.begin_switch(false);
    let switch = state.switch().expect("it switches");
    assert_eq!(switch.tabs, [stage, other]);
    assert_eq!(switch.chosen, other, "not the document shown already");
}
