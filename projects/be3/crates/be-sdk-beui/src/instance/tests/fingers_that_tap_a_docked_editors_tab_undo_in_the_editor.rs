use super::*;
use beui::input::{Input, TouchId, TouchPhase};
use beui::reactive::*;

thread_local! {
    static UNDONE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

struct UndoingRoot;

#[beui::reactive::component]
impl crate::BeuiRoot for UndoingRoot {
    #[beui::reactive::component]
    fn View(editor: crate::Editor) -> beui::styled::Root {
        use crate::EditorExt;
        use beui::dock::{DockPane, DockTab, Docking, DockingLayout};
        editor.keep_history(crate::OwnHistory {
            can_undo: create_memo(|| true),
            can_redo: create_memo(|| false),
            step: Callback::new(|_redo: bool| UNDONE.set(UNDONE.get() + 1)),
        });
        let layout = DockingLayout::<u64>::new();
        view! {
            <beui::styled::Root>
                <Docking layout>
                    <DockPane id="tabs">
                        <DockTab id=1u64 title="One">
                            <beui::styled::Frame />
                        </DockTab>
                    </DockPane>
                </Docking>
            </beui::styled::Root>
        }
    }
}

/// Each of its tabs is a window of its own, and a tap is told only to what asks for it there.
#[test]
fn fingers_that_tap_a_docked_editors_tab_undo_in_the_editor() {
    let mut session = session::<UndoingRoot>(Uuid::new_v4());
    show_docked(&mut session, &[(View::MAIN, 0)], true);
    let hosted = hosted_tabs(&[1], &[1], Some(1));
    session.host().receive_dock_updates(vec![hosted]);
    let shown = [(View::MAIN, 0), (View::dock(ViewId(1)), 1)];
    show_docked(&mut session, &shown, true);

    for phase in [TouchPhase::Start, TouchPhase::End] {
        for finger in [1, 2] {
            let touch = be_sdk_api::TimedInput {
                input: Input::Touch {
                    id: TouchId { device: 1, finger },
                    phase,
                    pos: beui::pos2(50.0 * finger as f32, 50.0),
                    force: None,
                },
                time_micros: None,
                over: None,
            };
            session.input(ViewId(1), &touch, None);
        }
    }
    show_docked(&mut session, &shown, true);
    assert_eq!(UNDONE.get(), 1);
}
