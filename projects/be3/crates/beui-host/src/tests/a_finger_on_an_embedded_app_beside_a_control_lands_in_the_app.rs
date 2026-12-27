use super::*;
use crate::ForwardedInput;
use crate::primitives::*;
use crate::reactive::*;
use crate::styled::Press;

#[test]
fn a_finger_on_an_embedded_app_beside_a_control_lands_in_the_app() {
    let _root = crate::reactive::RootScope::new();
    let (presses, heard) = (create_signal(0), create_signal(0));
    let document = build_node(move || {
        let press = Press::new().on_click(move || presses.update(|presses| *presses += 1));
        view! {
            <Canvas>
                <CanvasItem x=0.0 y=0.0 width=100.0 height=100.0>
                    <Interactive
                        focusable=true
                        on_forward={move |input: ForwardedInput| {
                            heard.update(|heard| *heard += input.events.len());
                        }}
                    >
                        <Embed slot={EmbedSlot::new()} punch=false />
                    </Interactive>
                </CanvasItem>
                <CanvasItem x=100.0 y=0.0 width=100.0 height=100.0>
                    <Interactive presses={press.presses()} on_pointer={press.on_pointer()}>
                        <Frame />
                    </Interactive>
                </CanvasItem>
            </Canvas>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());

    heard.set(0);
    harness.touch(TouchPhase::Start, pos2(96.0, 50.0));
    harness.touch(TouchPhase::End, pos2(96.0, 50.0));
    harness.frame(Vec::new());
    assert_eq!(presses.get_untracked(), 0);
    assert!(heard.get_untracked() > 0);

    harness.touch(TouchPhase::Start, pos2(104.0, 50.0));
    harness.touch(TouchPhase::End, pos2(104.0, 50.0));
    harness.frame(Vec::new());
    assert_eq!(presses.get_untracked(), 1);
}
