use super::*;
use crate::WindowEdge;
use crate::dock::{DockTabControl, use_dock_tab};
use crate::dock_host::unstyled::DockApi;
use crate::reactive::*;
use be_lib_stable_hash::HashMap;

type Controls = Stored<RefCell<HashMap<u64, DockTabControl>>>;

/// A tab's content that takes its presses itself, as a program's window does.
#[component]
fn Program(id: u64, controls: Controls, pressed: Signal<u32>) -> NodeId {
    let control = use_dock_tab().expect("it is in a tab");
    controls.value().borrow_mut().insert(id, control);
    let press = crate::unstyled::Press::new()
        .on_press(move |_: PointerPress| pressed.update(|pressed| *pressed += 1));
    view! {
        <Interactive presses={press.presses()} on_pointer={press.on_pointer()} capture_presses=true>
            <Frame @test_id={format!("program.{id}")} width=200.0 height=120.0 />
        </Interactive>
    }
}

#[test]
fn content_that_hands_on_its_press_moves_or_resizes_its_floating_window_or_dialog() {
    let _root = crate::reactive::RootScope::new();
    let dock = NodeRef::new();
    let controls: Controls = store(RefCell::new(HashMap::default()));
    let pressed = create_signal(0);
    let document = build_node(move || {
        let layout = dock::DockingLayout::<u64>::new();
        view! {
            <dock_host::styled::DockHost @node_ref=&dock>
                <dock::Docking layout>
                    <dock::DockPane id="desktop">
                        <dock::DockTab id=1u64 title="Docked">
                            <Program id=1u64 controls pressed />
                        </dock::DockTab>
                    </dock::DockPane>
                    <dock::DockWindow
                        id="window"
                        opens={dock::DockWindowOpening::At(Rect::from_min_size(pos2(100.0, 80.0), vec2(360.0, 240.0)))}
                    >
                        <dock::DockPane id="program">
                            <dock::DockTab id=2u64 title="Floating">
                                <Program id=2u64 controls pressed />
                            </dock::DockTab>
                        </dock::DockPane>
                    </dock::DockWindow>
                    <dock::DockDialog id=3u64 parent=2u64 title="Dialog" size={vec2(200.0, 120.0)}>
                        <Program id=3u64 controls pressed />
                    </dock::DockDialog>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let dock = dock.get();
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    for _ in 0..3 {
        harness.frame(Vec::new());
    }
    let window = |harness: &mut Harness| {
        let state = harness.document().api::<DockApi>(dock).state();
        state.window_rect(state.windows()[0]).expect("it is open")
    };
    let carry = |harness: &mut Harness, id: u64, edge: Option<WindowEdge>| {
        let control = controls.value().borrow()[&id].clone();
        with_installed(harness.document_mut(), || control.carry_window(edge));
    };
    // The program `id` hands on its press for `edge`, which then moves by `by`.
    let hand = |harness: &mut Harness, id: u64, edge: Option<WindowEdge>, by: Vec2| {
        carry(harness, id, edge);
        let from = harness.rect(harness.find(&format!("program.{id}"))).min + vec2(10.0, 100.0);
        let button = |pos, pressed| Input::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
        };
        harness.frame(vec![button(from, true)]);
        harness.frame(vec![Input::PointerMoved(from + by)]);
        harness.frame(vec![button(from + by, false)]);
        harness.frame(Vec::new());
    };

    let dialog = harness.rect(harness.find("program.3"));
    // Off the window, whose content it would cover.
    hand(&mut harness, 3, None, vec2(320.0, 60.0));
    assert_eq!(
        harness.rect(harness.find("program.3")),
        dialog.translate(vec2(320.0, 60.0)),
        "a dialog follows the pointer"
    );

    let before = window(&mut harness);
    hand(&mut harness, 2, None, vec2(50.0, 20.0));
    let moved = before.translate(vec2(50.0, 20.0));
    assert_eq!(window(&mut harness), moved, "a window follows the pointer");
    let corner = Some(WindowEdge::BottomRight);
    hand(&mut harness, 2, corner, vec2(40.0, 30.0));
    let resized = Rect::from_min_max(moved.min, moved.max + vec2(40.0, 30.0));
    assert_eq!(window(&mut harness), resized, "or its corner does");
    assert_eq!(pressed.get_untracked(), 0, "none was the program's");

    let from = harness.rect(harness.find("program.2")).min + vec2(10.0, 100.0);
    drag_with(&mut harness, from, from + vec2(9.0, 9.0), Modifiers::NONE);
    assert_eq!(
        window(&mut harness),
        resized,
        "the next press moves nothing"
    );
    assert_eq!(pressed.get_untracked(), 1, "and is the program's");
    hand(&mut harness, 1, None, vec2(30.0, 0.0));
    assert_eq!(pressed.get_untracked(), 2, "as is one on a docked tab");

    // What it handed on landed elsewhere.
    carry(&mut harness, 2, None);
    let docked = harness.rect(harness.find("program.1")).min + vec2(10.0, 100.0);
    drag_with(
        &mut harness,
        docked,
        docked + vec2(30.0, 0.0),
        Modifiers::NONE,
    );
    let from = harness.rect(harness.find("program.2")).min + vec2(10.0, 100.0);
    drag_with(&mut harness, from, from + vec2(9.0, 9.0), Modifiers::NONE);
    assert_eq!(
        window(&mut harness),
        resized,
        "so its next press moves nothing"
    );
    assert_eq!(pressed.get_untracked(), 4, "and is the program's");

    // A finger comes down with the mouse, whose press it hands on: the window goes with the finger,
    // from where that came down.
    for id in [2, 3] {
        let program = format!("program.{id}");
        let before = harness.rect(harness.find(&program));
        let mouse = before.min + vec2(10.0, 100.0);
        let finger = before.min + vec2(150.0, 20.0);
        let button = |pressed| Input::PointerButton {
            pos: mouse,
            button: PointerButton::Primary,
            pressed,
        };
        let by = vec2(0.0, 30.0);
        carry(&mut harness, id, None);
        harness.frame(vec![
            button(true),
            touch_event(1, TouchPhase::Start, finger),
        ]);
        harness.frame(vec![touch_event(1, TouchPhase::Move, finger + by)]);
        harness.frame(vec![
            touch_event(1, TouchPhase::End, finger + by),
            button(false),
        ]);
        harness.frame(Vec::new());
        assert_eq!(harness.rect(harness.find(&program)), before.translate(by));
    }
}
