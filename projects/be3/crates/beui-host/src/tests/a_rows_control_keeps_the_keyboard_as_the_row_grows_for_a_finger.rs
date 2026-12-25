use super::*;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_rows_control_keeps_the_keyboard_as_the_row_grows_for_a_finger() {
    let _root = crate::reactive::RootScope::new();
    let density = create_signal(Density::Compact);
    let pressed = create_signal(0);
    let dismiss = NodeRef::new();
    let (document, [_row]) = toolbar_of(move || {
        provide_density(create_memo(move || density.get()));
        [view! {
            <RowWithControls
                controls={move || view! {
                    <Button
                        @node_ref=&dismiss
                        label="Dismiss"
                        on_click={move || pressed.update(|pressed| *pressed += 1)}
                    />
                }}
            >
                <ActionRow label="Notice" on_click={|| {}} />
            </RowWithControls>
        }]
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    harness.key(Key::Tab, Modifiers::NONE);
    harness.key(Key::Tab, Modifiers::NONE);
    let small = harness.rect(dismiss.get());

    density.set(Density::Comfortable);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert!(harness.rect(dismiss.get()).height() > small.height());
    harness.key(Key::Enter, Modifiers::NONE);
    assert_eq!(pressed.get_untracked(), 1, "the button is the one it was");
}
