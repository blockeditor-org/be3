use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::styled::{Press, SelectableText};

/// A handle hangs below its line, so the nearest press to a finger on its top is the control at the
/// line's end.
#[test]
fn a_finger_on_a_selection_handle_beside_a_control_takes_the_handle() {
    let _root = crate::reactive::RootScope::new();
    let presses = create_signal(0);
    let (text, region, button) = (NodeRef::new(), NodeRef::new(), NodeRef::new());
    let document = build_node(move || {
        let press = Press::new().on_click(move || presses.update(|presses| *presses += 1));
        view! {
            <SelectableText @node_ref=&region>
                <List direction=Direction::Horizontal align=Align::Start spacing=4.0>
                    <Text @node_ref=&text>"hello world"</Text>
                    <Interactive
                        @node_ref=&button
                        presses={press.presses()}
                        on_pointer={press.on_pointer()}
                    >
                        <Frame width=60.0 height=12.0 />
                    </Interactive>
                </List>
            </SelectableText>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let line = harness.rect(text.get());
    let control = harness.rect(button.get());
    let on_world = pos2(line.right() - 4.0, line.center().y);
    harness.touch(TouchPhase::Start, on_world);
    harness.advance(Duration::from_secs(1));
    harness.frame(Vec::new());
    harness.touch(TouchPhase::End, on_world);
    harness.settle();
    assert_eq!(selected_text(&mut harness, region.get()), "world");

    let handle = pos2(line.right() - 2.0, line.bottom() + 1.0);
    let away = vec2(control.left() - handle.x, control.bottom() - handle.y);
    assert!(
        away.length() < 12.0,
        "the control is within reach: {away:?}"
    );
    let before = pos2(line.left() + 2.0, handle.y);
    harness.touch(TouchPhase::Start, handle);
    harness.touch(TouchPhase::Move, before);
    harness.touch(TouchPhase::End, before);
    harness.settle();
    assert_eq!(selected_text(&mut harness, region.get()), "w");
    assert_eq!(presses.get_untracked(), 0);
}
