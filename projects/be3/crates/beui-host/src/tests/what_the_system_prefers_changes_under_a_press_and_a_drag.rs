use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::styled::Button;
use crate::{MainPointer, PreferenceLayer, PreferenceSource, TextScale};

/// A mouse plugged in, or another text size, applies at once: a control being pressed grows or
/// shrinks under the finger and is still pressed, and a drag goes on.
#[test]
fn what_the_system_prefers_changes_under_a_press_and_a_drag() {
    let _root = crate::reactive::RootScope::new();
    let presses = create_signal(0);
    let (button, scroll) = (NodeRef::new(), NodeRef::new());
    let document = build_node(move || {
        view! {
            <PlainScroll @node_ref=&scroll>
                <Button
                    @node_ref=&button
                    label="Press"
                    on_click={move || presses.update(|presses| *presses += 1)}
                />
                <Frame height=2000.0 />
            </PlainScroll>
        }
    });
    let mut harness = Harness::new(document);
    let prefers = |harness: &mut Harness, pointer, scale| {
        harness.context().preferences().set_layer(
            PreferenceSource::System,
            PreferenceLayer {
                pointer: Some(pointer),
                system_text: Some(TextScale::new(scale)),
                ..PreferenceLayer::EMPTY
            },
        );
        harness.settle();
    };
    prefers(&mut harness, MainPointer::Coarse, 1.5);
    let (button, scroll) = (button.get(), scroll.get());
    let tall = harness.rect(button).height();
    let at = pos2(harness.rect(button).left() + 10.0, 10.0);

    harness.touch(TouchPhase::Start, at);
    prefers(&mut harness, MainPointer::Fine, 1.0);
    assert!(harness.rect(button).height() < tall);
    harness.touch(TouchPhase::End, at);
    harness.settle();
    assert_eq!(
        presses.get_untracked(),
        1,
        "the main pointer and the text size changed"
    );

    harness.touch(TouchPhase::Start, at);
    prefers(&mut harness, MainPointer::Coarse, 2.0);
    assert!(harness.rect(button).height() > tall);
    harness.touch(TouchPhase::End, at);
    harness.settle();
    assert_eq!(presses.get_untracked(), 2, "the text size changed");

    let from = pos2(at.x, 250.0);
    harness.touch(TouchPhase::Start, from);
    harness.touch(TouchPhase::Move, pos2(at.x, 150.0));
    prefers(&mut harness, MainPointer::Fine, 1.0);
    let offset = harness.document().scroll_offset(scroll);
    harness.touch(TouchPhase::Move, pos2(at.x, 100.0));
    assert!((harness.document().scroll_offset(scroll) - offset - 50.0).abs() < 0.01);
    harness.touch(TouchPhase::End, pos2(at.x, 100.0));
    harness.settle();
    assert_eq!(presses.get_untracked(), 2, "a drag presses nothing");
}
