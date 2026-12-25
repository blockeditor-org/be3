use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::{Forwarded, ForwardedInput};

#[test]
fn a_finger_over_a_forwarding_catcher_hovers_nothing() {
    let _root = RootScope::new();
    let heard = create_signal(Vec::<(bool, usize)>::new());
    let document = build_node(move || {
        view! {
            <Canvas>
                <CanvasItem x=0.0 y=0.0 width=100.0 height=100.0>
                    <Interactive
                        on_forward={move |input: ForwardedInput| {
                            let left = |event: &&Forwarded| **event == Forwarded::Left;
                            let lefts = input.events.iter().filter(left).count();
                            heard.update(|heard| heard.push((input.hovered, lefts)));
                        }}
                    >
                        <Frame />
                    </Interactive>
                </CanvasItem>
            </Canvas>
        }
    });
    let lefts =
        move || heard.with_untracked(|heard| heard.iter().map(|(_, left)| left).sum::<usize>());
    let hovered = move || heard.with_untracked(|heard| heard.iter().any(|(hovered, _)| *hovered));
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let (inside, moved) = (pos2(50.0, 50.0), pos2(50.0, 80.0));

    harness.finger_drag(&[inside, moved]);
    harness.settle();
    assert!(!heard.with_untracked(Vec::is_empty), "the finger is heard");
    assert!(!hovered(), "and hovers nothing");
    assert_eq!(lefts(), 0, "so nothing hears it leave");

    harness.frame(vec![Input::PointerMoved(inside)]);
    assert!(hovered(), "a mouse hovers");
    heard.set(Vec::new());
    harness.touch(TouchPhase::Start, moved);
    assert_eq!(lefts(), 1, "and leaves as a finger lands");
    harness.touch(TouchPhase::Move, inside);
    harness.touch(TouchPhase::End, inside);
    assert_eq!(lefts(), 1, "once");
}
