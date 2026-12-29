use super::*;
use be_sdk_api::{DockAlign, DockBarEdge, DockBarPlacement, DockEdge};
use beui::reactive::Signal;

thread_local! {
    static DOCKED: std::cell::Cell<Option<Signal<bool>>> = const { std::cell::Cell::new(None) };
}

struct LeavingRoot;

#[beui::reactive::component]
impl crate::BeuiRoot for LeavingRoot {
    #[beui::reactive::component]
    fn View(editor: crate::Editor) -> beui::styled::Root {
        use beui::dock::{DockBar, DockBarPlacement, DockEdge};
        use beui::dock::{DockPane, DockTab, Docking, DockingLayout};
        use beui::reactive::*;
        let _ = editor;
        let docked = create_signal(true);
        DOCKED.with(|held| held.set(Some(docked)));
        let layout = DockingLayout::<u64>::new();
        view! {
            <beui::styled::Root>
                <Show
                    value={docked}
                    fallback={|| view! {
                        <beui::styled::Frame />
                    }}
                >
                    <Docking layout>
                        <DockPane id="stage" bare=true>
                            <DockTab id=1u64 title="Stage">
                                <beui::styled::Frame />
                            </DockTab>
                        </DockPane>
                        <DockBar
                            id=3u64
                            parent=1u64
                            placement=DockBarPlacement::Over(DockEdge::Top, beui::dock::DockAlign::Center)
                        >
                            <BarProbe />
                        </DockBar>
                    </Docking>
                </Show>
            </beui::styled::Root>
        }
    }
}

/// The host goes on showing its bar until it hears that the dock is gone.
#[test]
fn a_docked_editor_that_takes_its_dock_away_goes_on_drawing() {
    let mut session = session::<LeavingRoot>(Uuid::new_v4());
    show_docked(&mut session, &[(View::MAIN, 0)], true);
    let edge = DockBarEdge {
        edge: DockEdge::Top,
        align: DockAlign::Center,
    };
    let update = hosted_stage(3, Some(1), DockBarPlacement::Over(edge));
    session.host().receive_dock_updates(vec![update]);
    let shown = [(View::MAIN, 0), (View::dock(ViewId(3)), 1)];
    show_docked(&mut session, &shown, true);
    show_docked(&mut session, &shown, true);

    let docked = DOCKED.get().expect("the app is built");
    docked.set(false);
    show_docked(&mut session, &shown, true);
    show_docked(&mut session, &shown, true);
}
