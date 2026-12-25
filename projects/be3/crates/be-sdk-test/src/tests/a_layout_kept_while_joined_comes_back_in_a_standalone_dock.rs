use super::*;
use be_sdk_api::{
    DockAlign, DockBarEdge, DockEdge, DockFree, DockNodeId, DockNodeKind, DockNodePlace,
    DockParent, DockTreeNode, DockWindowOpening, Rect,
};
use beui::dock::{DockAlign as Align, DockBarPlacement as Placement, DockEdge as Edge};
use std::collections::HashMap;

fn declared(messages: Vec<DockMessage>) -> HashMap<String, u64> {
    let declaration = messages
        .into_iter()
        .filter_map(|message| match message {
            DockMessage::Declare(declare) => declare.declaration,
            _ => None,
        })
        .next_back()
        .expect("the docked editor declares its dock");
    declaration
        .tabs
        .iter()
        .map(|tab| (tab.key.clone(), tab.tab.tab))
        .chain(
            declaration
                .bars
                .iter()
                .map(|bar| (bar.key.clone(), bar.tab.tab)),
        )
        .collect()
}

#[test]
fn a_layout_kept_while_joined_comes_back_in_a_standalone_dock() {
    let (mut joined, display, _) = standalone(DisplaySettingsContent::default(), true);
    let messages = joined.take_dock_messages();
    let mut root = DockRoot::default();
    root.hear(&messages);
    let ids = declared(messages);
    let window = Rect::from_min_size(beui::pos2(40.0, 30.0), beui::vec2(200.0, 150.0));
    let within = |id| {
        Some(DockParent {
            up: 0,
            id: DockNodeId::Made(id),
        })
    };
    let mut notes = root.tab("2");
    let pane = notes.parent.take().expect("the tab is in a pane");
    let pane = (root.0.node(&pane.id)).expect("the pane is in the tree");
    let windowed = vec![
        DockTreeNode {
            id: DockNodeId::Made(1),
            parent: None,
            place: DockNodePlace::Free(DockFree {
                opens: DockWindowOpening::At(window),
                placed: None,
                hidden: false,
                order: 0,
            }),
            kind: DockNodeKind::Window,
        },
        DockTreeNode {
            id: DockNodeId::Made(2),
            parent: within(1),
            place: DockNodePlace::Body,
            kind: pane.kind.clone(),
        },
        DockTreeNode {
            parent: within(2),
            place: DockNodePlace::At(0),
            ..notes
        },
    ];
    let left = DockBarPlacement::Beside(DockBarEdge {
        edge: DockEdge::Left,
        align: DockAlign::Center,
    });
    joined.receive_dock_updates(vec![
        root.change(windowed),
        hosted(&[ids["1"], ids["2"]], ids["3"], left),
    ]);
    kept_dock(&joined, display);

    let kept = joined.content::<DisplaySettingsContent>(Some(display));
    let (_alone, _, layout) = standalone(kept, false);
    assert_eq!(
        layout.bar_placement(&3),
        Some(Placement::Beside(Edge::Left, Align::Center)),
        "a bar moved while joined is where it was moved to"
    );
    let notes = layout.tab_of(&2).expect("the notes tab is declared");
    let stage = layout.tab_of(&1).expect("the stage tab is declared");
    let spec = layout.state().get_untracked().spec();
    let windowed = spec.windows.iter().find(|held| {
        held.root.as_ref().is_some_and(|root| {
            matches!(root, beui::dock::DockSpecNode::Pane(pane)
                if pane.entries.contains(&beui::dock::DockSpecEntry::Tab(notes)))
        })
    });
    assert_eq!(
        windowed.map(|held| held.opens),
        Some(beui::dock::DockWindowOpening::At(window)),
        "a tab moved out into a window while joined opens in a window of its own"
    );
    let main = format!("{:?}", spec.main);
    assert!(
        main.contains(&format!("Tab({stage:?})")),
        "the stage stays in the main area: {main}"
    );
}
