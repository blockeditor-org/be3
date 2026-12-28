use accesskit::Role;

use super::*;
use crate::primitives::{Interactive, Layers, Text};
use crate::reactive::*;
use crate::styled::Frame;
use crate::styled::*;

/// The E-paper theme dims nothing: what lies beneath a dialog stays out of reach all the same, and
/// a press beside it dismisses it.
#[test]
fn a_dialog_whose_scrim_is_clear_is_still_modal_and_dismissed_beside() {
    let _root = crate::reactive::RootScope::new();
    let open = create_signal(false);
    let pressed = create_signal(0);
    let document = build_node(move || {
        let press = unstyled::Press::new().on_click(move || pressed.update(|times| *times += 1));
        view! {
            <ThemeProvider theme=Theme::EPAPER>
                <Layers>
                    <Interactive presses={press.presses()} on_pointer={press.on_pointer()}>
                        <Frame fill=ColorRole::Background>
                            <Text>"beneath"</Text>
                        </Frame>
                    </Interactive>
                    <Dialog open={open} title="Discard" on_dismiss={move || open.set(false)}>
                        <Text>"Discard the changes?"</Text>
                    </Dialog>
                </Layers>
            </ThemeProvider>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    let beside = pos2(4.0, WIDE_VIEWPORT.y - 4.0);
    harness.click(beside);
    assert_eq!(
        pressed.get_untracked(),
        1,
        "it is pressed with nothing over it"
    );

    open.set(true);
    harness.settle();
    let modal = harness
        .accessible()
        .iter()
        .find(|node| node.role() == Role::Dialog)
        .map(|node| node.is_modal());
    assert_eq!(modal, Some(true));

    harness.click(beside);
    harness.settle();
    assert!(!open.get_untracked(), "a press beside it dismisses it");
    assert_eq!(pressed.get_untracked(), 1, "and goes no further");
}
