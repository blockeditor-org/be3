use super::*;
use crate::reactive::*;
use crate::styled::*;

/// As a button that opens a find bar does. The person may have closed the keyboard since they
/// tapped the text.
#[test]
fn a_press_that_focuses_another_field_asks_for_the_keyboard_again() {
    let _root = crate::reactive::RootScope::new();
    let finds = create_signal(false);
    let (document, [text, _found, find]) = toolbar_of(move || {
        [
            view! {
                <TextInput value="" />
            },
            view! {
                <TextInput value="" focused={finds} />
            },
            view! {
                <Button label="Find" on_click={move || finds.set(true)} />
            },
        ]
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let mut tap = |harness: &mut Harness, node: NodeId| {
        let at = harness.center(node);
        harness.touch(TouchPhase::Start, at);
        harness.touch(TouchPhase::End, at);
        harness.advance(Duration::from_secs(1));
        asked(&harness.frame(Vec::new()))
    };
    let first = tap(&mut harness, text);
    assert_eq!(tap(&mut harness, find), first + 1, "it asks for itself");

    let second = tap(&mut harness, text);
    finds.set(false);
    harness.frame(Vec::new());
    finds.set(true);
    harness.frame(Vec::new());
    let moved = asked(&harness.frame(Vec::new()));
    assert_eq!(
        moved, second,
        "what the program does by itself asks for none"
    );
}

fn asked(output: &crate::native::FrameOutput) -> u32 {
    match output.main().window.requests.ime.as_ref() {
        Some(area) => match area.keyboard {
            Keyboard::Shown { asks } => asks,
            Keyboard::Held => panic!("the keyboard is held back"),
        },
        None => panic!("no field has the focus"),
    }
}
