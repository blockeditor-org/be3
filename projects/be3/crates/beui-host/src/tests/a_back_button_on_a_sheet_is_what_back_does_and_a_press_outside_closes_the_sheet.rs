use super::*;
use crate::primitives::*;
use crate::reactive::*;
use beui::BackGesture;
use beui::styled::{BackButton, ModalSheet, Text};

/// A page of a sheet with a back button: the system's back does what the button does, and with
/// the button gone closes the sheet, which a press outside does either way. While the sheet slides
/// away, back is for what is beneath it.
#[test]
fn a_back_button_on_a_sheet_is_what_back_does_and_a_press_outside_closes_the_sheet() {
    let _root = crate::reactive::RootScope::new();
    let open = create_signal(true);
    let deeper = create_signal(true);
    let beneath = create_signal(0);
    let document = build_node(move || {
        beui::styled::on_back(true, move |gesture| {
            if gesture == BackGesture::Invoked {
                beneath.update(|beneath| *beneath += 1);
            }
        });
        view! {
            <Frame>
                <ModalSheet open on_dismiss={move || open.set(false)}>||
                    <Frame height=200.0>
                        <Show
                            value={deeper}
                            fallback={|| view! {
                                <Text>"The menu"</Text>
                            }}
                        >
                            <BackButton
                                label="Back to the menu"
                                on_click={move || deeper.set(false)}
                            />
                        </Show>
                    </Frame>
                </ModalSheet>
            </Frame>
        }
    });
    let mut harness = Harness::sized(document, vec2(390.0, 700.0));
    harness.settle();
    let back = |harness: &mut Harness| {
        harness.frame(vec![Input::Back(BackGesture::Invoked)]);
        harness.settle();
    };

    back(&mut harness);
    assert!(
        !deeper.get_untracked() && open.get_untracked(),
        "back does what the button does, and the sheet stays"
    );
    back(&mut harness);
    assert!(
        !open.get_untracked(),
        "with no button to press, back closes the sheet"
    );

    deeper.set(true);
    open.set(true);
    harness.settle();
    harness.click(pos2(195.0, 20.0));
    harness.settle();
    assert!(
        deeper.get_untracked() && !open.get_untracked(),
        "a press outside closes the sheet from any of its pages"
    );

    open.set(true);
    harness.settle();
    harness.click(pos2(195.0, 20.0));
    harness.frame(Vec::new());
    assert_eq!(beneath.get_untracked(), 0);
    harness.frame(vec![Input::Back(BackGesture::Invoked)]);
    assert!(
        deeper.get_untracked() && beneath.get_untracked() == 1,
        "a sheet on its way out takes no back, nor does its button"
    );
}
