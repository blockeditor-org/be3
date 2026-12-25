use super::*;
use crate::dock::{DockPane, DockSplit, DockTab, Docking, DockingLayout, Entry};
use crate::dock_host::styled::{DockDisplay, DockHostLayout};
use crate::reactive::*;
use beui::input::{Pen, PenPhase};

/// A tab carried by a finger or a pen that the system takes away goes back to its bar, with
/// the focus its press gave it, and the next drag is as any other: one whose display goes meanwhile still lands where it
/// is let go, and has the focus there.
#[test]
fn a_tab_whose_drag_is_cut_short_goes_back_and_one_let_go_has_the_focus() {
    let _root = crate::reactive::RootScope::new();
    let layout = DockingLayout::<u64>::new();
    let host = DockHostLayout::new();
    let document = build_node(move || {
        let tab = |id: u64| {
            view! {
                <DockTab id title={format!("Tab {id}")}>
                    <Frame />
                </DockTab>
            }
        };
        view! {
            <dock_host::styled::DockHost layout=host>
                <Docking layout focus=3u64>
                    <DockSplit id="split">
                        <DockPane id="left">{tab(1)}{tab(2)}</DockPane>
                        <DockPane id="right">{tab(3)}</DockPane>
                    </DockSplit>
                </Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    let half = WIDE_VIEWPORT.x / 2.0;
    let displays: Vec<DockDisplay> = (0..2u32)
        .map(|at| DockDisplay {
            display: at,
            name: format!("display-{at}"),
            screen: Rect::from_min_size(pos2(half * at as f32, 0.0), vec2(half, WIDE_VIEWPORT.y)),
        })
        .collect();
    host.set_displays(displays.clone());
    harness.settle();
    let pane_of = |id: u64| {
        let tab = layout.tab_of(&id).expect("the tab is declared");
        let state = layout.state().get_untracked();
        state.locate(Entry::Tab(tab)).expect("it is in a pane").0
    };
    let focused = || layout.state().get_untracked().focused_tab();
    let from = harness.center(harness.find("dock.tab.1"));
    let onto = harness.center(harness.find("dock.tab.3"));
    let bars = || {
        let state = layout.state().get_untracked();
        let panes = state.leaves(state.main()).into_iter();
        panes.map(|pane| state.entries(pane)).collect::<Vec<_>>()
    };
    let before = (bars(), layout.tab_of(&1));
    let way = [from + vec2(0.0, 40.0), onto + vec2(0.0, 40.0), onto];

    harness.touch(TouchPhase::Start, from);
    for at in way {
        harness.touch(TouchPhase::Move, at);
    }
    harness.touch(TouchPhase::Cancel, onto);
    harness.settle();
    assert_eq!(
        (bars(), focused()),
        before,
        "the finger's tab is back in its bar"
    );

    let pen = |phase, pos| Input::Pen {
        phase,
        pos,
        pen: Pen {
            pressure: 0.5,
            tilt: Vec2::ZERO,
            eraser: false,
        },
    };
    harness.frame(vec![pen(PenPhase::Move, from)]);
    harness.frame(vec![pen(PenPhase::Down(PointerButton::Primary), from)]);
    for at in way {
        harness.frame(vec![pen(PenPhase::Move, at)]);
    }
    harness.frame(vec![pen(PenPhase::Gone, onto)]);
    harness.settle();
    assert_eq!(
        (bars(), focused()),
        before,
        "the pen's tab is back in its bar"
    );

    harness.click(onto);
    assert_eq!(focused(), layout.tab_of(&3));
    harness.down(from, PointerButton::Primary);
    for at in way {
        harness.hover(at);
    }
    host.set_displays(displays[..1].to_vec());
    harness.settle();
    harness.hover(onto - vec2(4.0, 0.0));
    harness.up(onto - vec2(4.0, 0.0), PointerButton::Primary);
    harness.settle();
    assert_eq!(pane_of(1), pane_of(3), "it lands though a display went");
    assert_eq!(
        focused(),
        layout.tab_of(&1),
        "what was let go has the focus"
    );

    harness.down(from, PointerButton::Primary);
    for at in way {
        harness.hover(at);
    }
    // Its whole dock goes with it in the hand.
    drop(harness);
}
