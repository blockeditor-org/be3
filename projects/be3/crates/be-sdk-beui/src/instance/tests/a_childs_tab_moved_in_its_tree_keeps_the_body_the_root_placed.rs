use super::*;
use be_sdk_api::{
    ChildContent, ChildId, DockDirection, DockJoined, DockJoinedEdit, DockLength, DockNodeKind,
    DockNodePlace, DockSide, DockStack, DockTabHold, DockTabPath, DockUpdate, OwnedTree,
};

fn bodies(session: &EditorSession) -> Vec<(DockTabPath, ChildId, f32)> {
    let placed = session.placed_children(ViewId::MAIN).into_iter();
    let bodies = placed.filter_map(|placed| match &placed.content {
        ChildContent::DockTab(tab) => Some((tab.clone(), placed.child, placed.rect.min.x)),
        _ => None,
    });
    bodies.collect()
}

#[test]
fn a_childs_tab_moved_in_its_tree_keeps_the_body_the_root_placed() {
    let mut session = docked_session();
    show_docked(&mut session, &[(View::MAIN, 6)], false);
    let child = session.placed_children(ViewId::MAIN)[0].child;
    let side = |second| {
        DockNodePlace::Side(DockSide {
            second,
            length: DockLength::Share(0.5),
        })
    };
    let pane = |id: &str, second, shows: &str| {
        let stack = DockStack {
            active: Some(own_node(shows)),
            ..dock_stack()
        };
        dock_node(id, Some("main"), side(second), DockNodeKind::Stack(stack))
    };
    let tab = |id: &str, pane, at| {
        let kind = DockNodeKind::Tab(DockTabHold::Locked);
        dock_node(id, Some(pane), DockNodePlace::At(at), kind)
    };
    let split = DockNodeKind::Split(DockDirection::Horizontal);
    let nodes = vec![
        dock_node("main", None, DockNodePlace::Body, split),
        pane("left", false, "5"),
        pane("right", true, "6"),
        tab("5", "left", 0),
        tab("7", "left", 1),
        tab("6", "right", 0),
    ];
    let mut tree = OwnedTree::default();
    let mut edit = |session: &mut EditorSession, put, first: Vec<DockUpdate>| {
        let edit = tree.change(put, Vec::new()).expect("it is a tree");
        let edit = edit.expect("something changes");
        let mut updates = first;
        updates.push(DockUpdate::ChildEdit(DockJoinedEdit {
            child,
            tree: 1,
            edit,
        }));
        session.host().receive_dock_updates(updates);
        for _ in 0..3 {
            show_docked(session, &[(View::MAIN, 6)], false);
        }
    };
    let declared = dock_of(vec![
        dock_tab(5, "Five"),
        dock_tab(6, "Six"),
        dock_tab(7, "Seven"),
    ]);
    let first = vec![
        DockUpdate::Child(be_sdk_api::DockDeclaredChild {
            child,
            declaration: Some(declared),
        }),
        DockUpdate::Joined(DockJoined {
            child,
            tree: 1,
            owner: Vec::new(),
            tab: 0,
            block: DOCKED_CHILD.into_bytes(),
        }),
    ];
    edit(&mut session, nodes, first);
    let five = DockTabPath::own(5).through(child);
    let find = |session: &EditorSession| {
        let mut bodies = bodies(session).into_iter();
        bodies.find(|(tab, _, _)| *tab == five)
    };
    let (_, body, left) = find(&session).expect("the left pane shows its first tab");

    let moved = tab("5", "right", 1);
    edit(
        &mut session,
        vec![moved, pane("right", true, "5")],
        Vec::new(),
    );
    let (_, after, right) = find(&session).expect("the right pane shows the tab moved to it");
    assert!(right > left, "it is in the other pane: {left} to {right}");
    assert_eq!(after, body, "its body was moved, not made anew");
}
