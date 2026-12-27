use super::*;
use be_sdk_api::{ChildContent, ChildPlacement, DockHold, DockMessage};

fn placed_children(session: &EditorSession) -> Vec<ChildPlacement> {
    session.placed_children(ViewId::MAIN).to_vec()
}

#[test]
fn a_root_lets_go_of_a_docked_child_whose_tab_names_another_editor() {
    let mut session = docked_session();
    show_docked(&mut session, &[(View::MAIN, 0)], false);
    let child = placed_children(&session)[0].child;
    dock_messages(&mut session);
    let dock = dock_of(vec![dock_tab(5, "Inner")]);
    let declared = child_dock(child, dock, pane_tree(dock_stack(), &[5]));
    session.host().receive_dock_updates(declared);
    show_docked(&mut session, &[(View::MAIN, 0)], false);
    show_docked(&mut session, &[(View::MAIN, 0)], false);
    dock_messages(&mut session);

    let other = Uuid::from_u128(13);
    let edited_with = EDITED_WITH.with(std::cell::Cell::get);
    edited_with.expect("the tab is built").set(Some(other));
    show_docked(&mut session, &[(View::MAIN, 0)], false);
    show_docked(&mut session, &[(View::MAIN, 0)], false);
    let released = dock_messages(&mut session)
        .into_iter()
        .any(|message| match message {
            DockMessage::Host(host) => {
                host.child.child == child && matches!(host.hold, DockHold::Released)
            }
            _ => false,
        });
    assert!(released, "the root holds the editor before no longer");
    let placed = placed_children(&session);
    assert_eq!(placed.len(), 1, "the tab's own body is back, and no other");
    assert_ne!(placed[0].child, child);
    assert!(matches!(
        placed[0].content,
        ChildContent::Block { editor: Some(editor), .. } if editor == other.into_bytes()
    ));
}
