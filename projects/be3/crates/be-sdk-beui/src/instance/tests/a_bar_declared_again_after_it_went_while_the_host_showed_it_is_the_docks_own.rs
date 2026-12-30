use super::*;
use be_sdk_api::{DockAlign, DockBarEdge, DockBarPlacement, DockEdge, DockMessage};
use beui::reactive::Signal;
use std::cell::Cell;

thread_local! {
    static LENT: Cell<Option<Signal<bool>>> = const { Cell::new(None) };
}

struct ChildInABarRoot;

#[beui::reactive::component]
impl crate::BeuiRoot for ChildInABarRoot {
    #[beui::reactive::component]
    fn View(editor: crate::Editor) -> beui::styled::Root {
        use crate::{ChildBlock, ChildState, ChildTarget};
        use beui::dock::{DockBar, DockPane, DockTab, Docking};
        use beui::reactive::*;
        let lent = create_signal(true);
        LENT.set(Some(lent));
        view! {
            <beui::styled::Root>
                <Docking>
                    <DockPane id="stage" bare=true>
                        <DockTab id=1u64 title="Stage">
                            <beui::styled::Frame />
                        </DockTab>
                    </DockPane>
                    <Show value={lent}>
                        <DockBar id=3u64 parent=1u64>
                            <beui::styled::Frame
                                width=beui::styled::Length::Size(beui::styled::Size::Custom(120.0))
                                height=beui::styled::Length::Size(beui::styled::Size::Custom(24.0))
                            >
                                <ChildBlock
                                    editor={editor}
                                    block={Some(ChildTarget::new(DOCKED_CHILD, DOCKED_CHILD_TYPE))}
                                    mode=be_sdk_api::ChildMode::Live
                                    on_state={move |_: ChildState| {}}
                                />
                            </beui::styled::Frame>
                        </DockBar>
                    </Show>
                </Docking>
            </beui::styled::Root>
        }
    }
}

/// An editor that shows its dock itself stops declaring a bar while its host shows it. Declared
/// again by the same id, the bar is the editor's to show as at first.
#[test]
fn a_bar_declared_again_after_it_went_while_the_host_showed_it_is_the_docks_own() {
    let mut session = session::<ChildInABarRoot>(Uuid::new_v4());
    // Whether the editor's own view shows the bar, by the child in it.
    let main = |session: &mut EditorSession| {
        let (main, request) = dock_screen(View::MAIN, 0, false);
        session.place(&[main], &[request]);
        session.run(ViewId::MAIN);
        session.run(ViewId::MAIN);
        !session.placed_children(ViewId::MAIN).is_empty()
    };
    let declared = |session: &mut EditorSession| {
        let messages = dock_messages(session).into_iter();
        let declared = messages.filter_map(|message| match message {
            DockMessage::Declare(declare) => declare.declaration,
            _ => None,
        });
        let last = declared.last();
        last.and_then(|declared| declared.bars.into_iter().next())
    };
    assert!(main(&mut session));
    let bar = declared(&mut session).expect("it lends its bar").tab.tab;

    let edge = DockBarEdge {
        edge: DockEdge::Top,
        align: DockAlign::Center,
    };
    let held = hosted_stage(bar, Some(1), DockBarPlacement::Over(edge));
    session.host().receive_dock_updates(vec![held]);
    let views = [ViewId::MAIN, ViewId(bar)];
    let screens = [View::MAIN, View::dock(ViewId(bar))];
    let screens = [0, 1].map(|at| dock_screen(screens[at], at as u64, false));
    let (placements, requests): (Vec<_>, Vec<_>) = screens.into_iter().unzip();
    session.place(&placements, &requests);
    session.frame(&views);
    session.frame(&views);
    let own = session.placed_children(ViewId::MAIN);
    assert!(own.is_empty(), "the host shows it");

    let lent = LENT.get().expect("the root is built");
    lent.set(false);
    session.frame(&views);
    let none = hosted_tabs(&[1], &[1], Some(1));
    session.host().receive_dock_updates(vec![none]);
    assert!(!main(&mut session));
    assert_eq!(declared(&mut session), None, "it lends none");

    lent.set(true);
    assert!(main(&mut session));
    assert!(declared(&mut session).is_some());

    // The host may not have closed the bar's view by the time it is declared again.
    let held = hosted_stage(bar, Some(1), DockBarPlacement::Over(edge));
    session.host().receive_dock_updates(vec![held.clone()]);
    session.place(&placements, &requests);
    session.frame(&views);
    session.frame(&views);
    lent.set(false);
    session.frame(&views);
    let none = hosted_tabs(&[1], &[1], Some(1));
    session.host().receive_dock_updates(vec![none]);
    session.frame(&views);
    session.frame(&views);
    lent.set(true);
    session.frame(&views);
    session.host().receive_dock_updates(vec![held]);
    session.frame(&views);
    session.frame(&views);
    let shown = session.placed_children(ViewId(bar));
    assert!(!shown.is_empty(), "its view shows it again");
    let own = session.placed_children(ViewId::MAIN);
    assert!(own.is_empty(), "and the editor's own does not");
}
