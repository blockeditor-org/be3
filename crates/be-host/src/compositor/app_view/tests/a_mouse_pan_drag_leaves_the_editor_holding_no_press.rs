use super::*;
use std::{cell::RefCell, rc::Rc};

fn mouse(phase: PointerPhase, x: f32, y: f32) -> Forwarded {
    Forwarded::Pointer {
        event: PointerEvent {
            pointer: beui::PointerId::Mouse,
            window: beui::WindowId::MAIN,
            phase,
            pos: pos2(x, y),
            modifiers: Default::default(),
            clicks: 1,
            force: None,
            pen: None,
            predicted: None,
            time: std::time::Instant::now(),
            source: 0,
            rested: false,
        },
        over: None,
    }
}

fn input(events: Vec<Forwarded>) -> ForwardedInput {
    ForwardedInput {
        events,
        rect: Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(400.0, 300.0)),
        hovered: true,
        focused: true,
        pointer: None,
        modifiers: Default::default(),
    }
}

#[test]
fn a_mouse_pan_drag_leaves_the_editor_holding_no_press() {
    let _root = beui::reactive::RootScope::new();
    let panned = Rc::new(RefCell::new(Vec2::ZERO));
    let pan = Callback::new({
        let panned = panned.clone();
        move |delta: Vec2| *panned.borrow_mut() += delta
    });
    let mut steering = Steering::IDLE;
    // What the editor's program hears of what the steering hands on.
    let mut replay = beui::Replay::default();
    let mut heard = |forwarded: ForwardedInput| -> Vec<beui::Input> {
        replay
            .replay(&forwarded, 1.0, |_, _| beui::Aim::Own)
            .into_iter()
            .map(|replayed| replayed.input)
            .collect()
    };
    let down = steering.steer(
        input(vec![mouse(
            PointerPhase::Down(PointerButton::Primary),
            100.0,
            100.0,
        )]),
        pan,
    );
    heard(down);
    let cancel = steering.take_over(pan).expect("the press is taken over");
    assert!(
        heard(cancel).contains(&beui::Input::PointersCancelled),
        "the editor hears every press it held cancelled"
    );
    let rest = steering.steer(
        input(vec![
            mouse(PointerPhase::Move, 140.0, 100.0),
            mouse(PointerPhase::Up(PointerButton::Primary), 140.0, 100.0),
        ]),
        pan,
    );
    assert!(
        rest.events.is_empty(),
        "and nothing of the drag or its release"
    );
    assert_eq!(*panned.borrow(), Vec2::new(40.0, 0.0));
}
