use super::*;
use be_sdk_api::{
    ChildContent, DockDeclaredChild, DockHold, DockLeft, DockMessage, DockTabPath, DockUpdate,
};

fn declare(
    session: &mut EditorSession,
    child: be_sdk_api::ChildId,
    declared: bool,
) -> Vec<DockHold> {
    let updates = match declared {
        true => {
            let dock = dock_of(vec![dock_tab(5, "Inner")]);
            child_dock(child, dock, pane_tree(dock_stack(), &[5]))
        }
        false => vec![
            DockUpdate::Child(DockDeclaredChild {
                child,
                declaration: None,
            }),
            DockUpdate::Left(DockLeft { child, tree: 1 }),
        ],
    };
    session.host().receive_dock_updates(updates);
    show_docked(session, &[(View::MAIN, 0)], false);
    show_docked(session, &[(View::MAIN, 0)], false);
    dock_messages(session)
        .into_iter()
        .filter_map(|message| match message {
            DockMessage::Host(host) if host.child.child == child => Some(host.hold),
            _ => None,
        })
        .collect()
}

fn block_child(session: &EditorSession) -> Option<be_sdk_api::ChildId> {
    session
        .placed_children(ViewId::MAIN)
        .iter()
        .find(|placed| matches!(placed.content, ChildContent::Block { .. }))
        .map(|placed| placed.child)
}

fn tab_bodies(session: &EditorSession) -> Vec<DockTabPath> {
    session
        .placed_children(ViewId::MAIN)
        .iter()
        .filter_map(|placed| match &placed.content {
            ChildContent::DockTab(tab) => Some(tab.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_root_hosts_a_childs_dock_again_after_the_child_withdraws_and_redeclares_it() {
    let mut session = docked_session();
    show_docked(&mut session, &[(View::MAIN, 0)], false);
    let child = block_child(&session).expect("the tab places its child");
    dock_messages(&mut session);
    declare(&mut session, child, true);
    assert_eq!(tab_bodies(&session), [DockTabPath::own(5).through(child)]);

    assert_eq!(
        declare(&mut session, child, false),
        [DockHold::Placing],
        "the root says it places the child in its tab again"
    );
    let layout = LAYOUT
        .with(std::cell::Cell::get)
        .expect("the app made its layout");
    assert!(
        layout
            .state()
            .get_untracked()
            .contains(beui::dock::TabId::new(1)),
        "the child's own tab comes back while it declares nothing"
    );
    assert!(tab_bodies(&session).is_empty());
    assert_eq!(
        block_child(&session),
        Some(child),
        "the tab places the same child it placed before it was hosted"
    );

    declare(&mut session, child, true);
    assert_eq!(
        BODIES.with(std::cell::Cell::get),
        1,
        "the tab placing the child is built once and kept"
    );
    let state = layout.state().get_untracked();
    assert!(state.find_group("joined:1").is_some());
    assert_eq!(
        tab_bodies(&session),
        [DockTabPath::own(5).through(child)],
        "the root places the redeclared dock's tab bodies"
    );
}
