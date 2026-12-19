use super::*;
use crate::FingerClaim;
use crate::primitives::*;
use crate::reactive::*;
use beui::PointerPress;

#[test]
fn a_drag_whose_moves_share_a_frame_with_its_press_and_release_keeps_both_ends() {
    let _root = crate::reactive::RootScope::new();
    let presses = create_signal::<Vec<Pos2>>(Vec::new());
    let drags = create_signal::<Vec<Pos2>>(Vec::new());
    let document = build_node(move || {
        let press = beui::styled::Press::new()
            .on_press(move |press: PointerPress| presses.update(|presses| presses.push(press.pos)));
        let gesture = beui::styled::Drag::new()
            .on_drag(move |press: PointerPress| drags.update(|drags| drags.push(press.pos)))
            .press(press);
        view! {
            <Interactive
                presses={gesture.presses()}
                on_pointer={gesture.on_pointer()}
                takes={FingerClaim::all()}
            >
                <Frame width=300.0 height=300.0 />
            </Interactive>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());

    harness.frame(vec![
        touch_event(1, TouchPhase::Start, pos2(100.0, 100.0)),
        touch_event(1, TouchPhase::Move, pos2(110.0, 100.0)),
    ]);
    harness.frame(vec![
        touch_event(1, TouchPhase::Move, pos2(110.0, 110.0)),
        touch_event(1, TouchPhase::End, pos2(110.0, 110.0)),
    ]);

    assert_eq!(
        presses.get_untracked(),
        vec![pos2(100.0, 100.0)],
        "the press is where the finger landed"
    );
    assert_eq!(
        drags.get_untracked(),
        vec![pos2(110.0, 100.0), pos2(110.0, 110.0)],
        "the move made in the frame of the release is still dragged to"
    );
}
