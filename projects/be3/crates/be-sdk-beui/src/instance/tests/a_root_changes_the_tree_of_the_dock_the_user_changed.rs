use super::*;
use be_sdk_api::{
    ChildId, DockChildRequest, DockMessage, DockNodeKind, DockRequest, DockStack, DockTabPath,
    DockUpdate, dock_prefix,
};

const NESTED: ChildId = ChildId(40);

/// What the root says it changed of each layout tree.
fn edits(session: &mut EditorSession) -> Vec<(u64, be_sdk_api::DockEdit)> {
    let messages = dock_messages(session).into_iter();
    let edits = messages.filter_map(|message| match message {
        DockMessage::ChildEdit(edited) => Some((edited.tree, edited.edit)),
        _ => None,
    });
    edits.collect()
}

#[test]
fn a_root_changes_the_tree_of_the_dock_the_user_changed() {
    let mut session = docked_session();
    show_docked(&mut session, &[(View::MAIN, 6)], false);
    let child = session.placed_children(ViewId::MAIN)[0].child;
    let mut outer = dock_of(vec![dock_tab(5, "Five"), dock_tab(6, "Six")]);
    let inner = dock_of(vec![dock_tab(7, "Seven"), dock_tab(8, "Eight")]);
    let prefix = dock_prefix("6", Uuid::from_bytes([7; 16]));
    assert!(outer.splice(6, NESTED, &prefix, &inner, None));
    // The two docks call their panes the same.
    let shows = |tab: &str| DockStack {
        active: Some(own_node(tab)),
        ..dock_stack()
    };
    let mut updates = child_dock(child, outer, pane_tree(shows("6"), &[5, 6]));
    updates.extend(joined_tree(
        child,
        2,
        &[NESTED],
        6,
        pane_tree(shows("7"), &[7, 8]),
    ));
    session.host().receive_dock_updates(updates);
    for _ in 0..3 {
        show_docked(&mut session, &[(View::MAIN, 6)], false);
    }
    assert_eq!(edits(&mut session), [], "hosting them changes neither");

    let shown = DockTabPath {
        via: vec![NESTED],
        tab: 8,
    };
    let asked = DockUpdate::ChildRequest(DockChildRequest {
        child,
        request: DockRequest::Show(shown),
    });
    session.host().receive_dock_updates(vec![asked]);
    for _ in 0..2 {
        show_docked(&mut session, &[(View::MAIN, 6)], false);
    }
    let edited = edits(&mut session);
    let [(2, edit)] = edited.as_slice() else {
        panic!("the inner dock's tree alone changed: {edited:?}");
    };
    let [node] = edit.put.as_slice() else {
        panic!("by the pane alone: {edit:?}");
    };
    assert_eq!(node.id, own_node("pane"));
    assert!(
        matches!(&node.kind, DockNodeKind::Stack(stack) if stack.active == Some(own_node("8")))
    );
    assert_eq!(edit.gone, []);
}
