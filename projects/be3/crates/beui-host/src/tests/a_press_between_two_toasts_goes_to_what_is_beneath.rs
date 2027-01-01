use super::*;
use crate::primitives::Interactive;
use crate::styled::{Frame, Toasts};

#[test]
fn a_press_between_two_toasts_goes_to_what_is_beneath() {
    let _root = crate::reactive::RootScope::new();
    let pressed = create_signal(0);
    let document = build_node(move || {
        let area = NodeRef::new();
        let toast = |id: u64, message: &str| Toast {
            id,
            message: message.to_owned(),
            ..Toast::default()
        };
        let toasts = vec![toast(1, "Saved"), toast(2, "Moved to the trash")];
        let press =
            unstyled::Press::new().on_click(move || pressed.update(|pressed| *pressed += 1));
        view! {
            <Interactive presses={press.presses()} on_pointer={press.on_pointer()}>
                <Frame @node_ref=&area>
                    <Toasts anchor={area} toasts on_dismiss={|_: u64| {}} />
                </Frame>
            </Interactive>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let short = harness.next_rect("toast.1").expect("the first shows");
    let long = harness.next_rect("toast.2").expect("the second shows");
    assert!(
        short.left() > long.left(),
        "each is as wide as its text: {short:?} and {long:?}"
    );
    for (beside, at) in [
        (
            "between them",
            pos2(short.center().x, (short.bottom() + long.top()) / 2.0),
        ),
        (
            "beside the shorter",
            pos2(long.left() + 2.0, short.center().y),
        ),
        ("beneath them", pos2(long.center().x, long.bottom() + 4.0)),
    ] {
        pressed.set(0);
        harness.click(at);
        assert_eq!(pressed.get_untracked(), 1, "{beside}");
    }
    harness.click(pos2(short.left() + 8.0, short.center().y));
    assert_eq!(pressed.get_untracked(), 1, "a toast takes its own");
}
