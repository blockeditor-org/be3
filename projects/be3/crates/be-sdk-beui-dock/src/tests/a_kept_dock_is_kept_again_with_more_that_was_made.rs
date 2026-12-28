use super::*;

/// What the user made has names of its own as a dock is kept, and has them still as it is laid out
/// again. What they make after that is given others.
#[test]
fn a_kept_dock_is_kept_again_with_more_that_was_made() {
    let window = |number: u64, held: u64| DockSpecWindow {
        key: format!("made:{number}"),
        opens: DockWindowOpening::At(Rect::from_min_size(pos2(4.0, 8.0), vec2(300.0, 200.0))),
        placed: None,
        hidden: false,
        root: Some(DockSpecNode::Pane(pane(
            &format!("made:{}", number + 1),
            vec![tab(held)],
        ))),
    };
    let keys: TabKeys = (1..=3)
        .map(|tab| (TabId::new(tab), format!("tab {tab}")))
        .collect();
    let kept = |spec: &DockSpec| kept_nodes(&DockState::from_spec(spec), &keys);
    let first = kept(&DockSpec {
        main: Some(DockSpecNode::Pane(pane("stage", vec![tab(1)]))),
        windows: vec![window(4, 2)],
        ..DockSpec::default()
    });
    let mut again = own_state(&first, &keys).spec();
    again.windows.insert(0, window(7, 3));
    let second = kept(&again);
    let names: std::collections::HashSet<_> = second.iter().map(|node| &node.id).collect();
    assert_eq!(names.len(), second.len(), "{second:#?}");
}
