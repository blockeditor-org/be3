use super::*;
use crate::reactive::*;

#[test]
fn a_focus_request_focuses_a_button_when_it_turns_true_and_not_again_while_it_stays() {
    let _root = crate::reactive::RootScope::new();
    let wanted = create_signal(false);
    let (document, [first, asked]) = toolbar_of(move || {
        [
            view! {
                <LabelledButton label="First" />
            },
            view! {
                <unstyled::Button focus_request={wanted}>
                    <ButtonFace label="Asked" />
                </unstyled::Button>
            },
        ]
    });
    let first_focus = document.api::<unstyled::ButtonApi>(first).focused();
    let asked_focus = document.api::<unstyled::ButtonApi>(asked).focused();
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    assert!(
        !asked_focus.get(),
        "a request that starts false takes nothing"
    );

    wanted.set(true);
    harness.frame(Vec::new());
    assert!(
        asked_focus.get(),
        "the request turning true takes the focus"
    );

    harness.key(Key::Tab, Modifiers::SHIFT);
    assert!(first_focus.get());
    harness.frame(Vec::new());
    assert!(
        !asked_focus.get(),
        "a request held true does not take the focus back"
    );

    wanted.set(false);
    harness.frame(Vec::new());
    wanted.set(true);
    harness.frame(Vec::new());
    assert!(asked_focus.get(), "asking again after letting go takes it");
}
