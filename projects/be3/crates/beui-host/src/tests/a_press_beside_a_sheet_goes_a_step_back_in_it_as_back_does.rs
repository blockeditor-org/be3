use super::*;
use crate::reactive::*;
use beui::BackGesture;
use beui::styled::{Dialog, Text};

/// What hears back in a dialog hears a press on its scrim first, a sheet as a card.
#[test]
fn a_press_beside_a_sheet_goes_a_step_back_in_it_as_back_does() {
    for width in [390.0, 1000.0] {
        let _root = crate::reactive::RootScope::new();
        let open = create_signal(true);
        let deeper = create_signal(true);
        let document = build_node(move || {
            view! {
                <Dialog
                    open
                    title="A form"
                    on_dismiss={move || open.set(false)}
                >
                    <Show value={deeper}>
                        <Deeper back={move || deeper.set(false)} />
                    </Show>
                </Dialog>
            }
        });
        let mut harness = Harness::sized(document, vec2(width, 700.0));
        harness.settle();

        harness.click(pos2(width / 2.0, 10.0));
        harness.settle();
        assert!(
            !deeper.get_untracked() && open.get_untracked(),
            "the press goes a step back at {width}"
        );
        harness.click(pos2(width / 2.0, 10.0));
        harness.settle();
        assert!(!open.get_untracked(), "and only then closes it at {width}");
    }
}

#[component]
fn Deeper(back: Callback<()>) -> NodeId {
    beui::styled::on_back(true, move |gesture| {
        if gesture == BackGesture::Invoked {
            back.call(());
        }
    });
    view! {
        <Text>"What was typed"</Text>
    }
}
