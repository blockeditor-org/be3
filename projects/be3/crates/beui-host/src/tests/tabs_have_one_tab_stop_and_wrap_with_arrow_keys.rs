use super::*;
use crate::primitives::{List, Text};
use crate::reactive::*;
use crate::unstyled::{ChoiceKind, ChoiceOptionHandle};

#[test]
fn tabs_have_one_tab_stop_and_wrap_with_arrow_keys() {
    let (document, [_before, tabs, after]) = toolbar_of(|| {
        [
            view! {
                <LabelledButton label="Before" />
            },
            view! {
                <unstyled::Choice
                    values={vec!["One", "Two", "Three"]}
                    selected=Some("Two")
                    kind=ChoiceKind::Tabs
                >
                    <List direction=Direction::Horizontal spacing=0.0>
                        <ForEach value={vec!["One", "Two", "Three"]}>|value: &'static str|
                            <unstyled::ChoiceOption value label=value>|_: ChoiceOptionHandle|
                                <Text color=Color32::WHITE>{value}</Text>
                            </unstyled::ChoiceOption>
                        </ForEach>
                    </List>
                </unstyled::Choice>
            },
            view! {
                <LabelledButton label="After" />
            },
        ]
    });
    let after_focus = document.api::<unstyled::ButtonApi>(after).focused();
    let mut harness = Harness::new(document);
    harness.key(Key::Tab, Modifiers::NONE);
    harness.key(Key::Tab, Modifiers::NONE);
    harness.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(
        harness
            .document()
            .api::<styled::ChoiceApi<&str>>(tabs)
            .selected(),
        Some("Three")
    );
    harness.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(
        harness
            .document()
            .api::<styled::ChoiceApi<&str>>(tabs)
            .selected(),
        Some("One")
    );
    harness.key(Key::End, Modifiers::NONE);
    assert_eq!(
        harness
            .document()
            .api::<styled::ChoiceApi<&str>>(tabs)
            .selected(),
        Some("Three")
    );
    harness.key(Key::ArrowDown, Modifiers::NONE);
    assert_eq!(
        harness
            .document()
            .api::<styled::ChoiceApi<&str>>(tabs)
            .selected(),
        Some("Three")
    );
    harness.key(Key::Home, Modifiers::NONE);
    assert_eq!(
        harness
            .document()
            .api::<styled::ChoiceApi<&str>>(tabs)
            .selected(),
        Some("One")
    );
    harness.key(Key::Tab, Modifiers::NONE);
    assert!(after_focus.get());
    harness.key(Key::Tab, Modifiers::SHIFT);
    harness.key(Key::ArrowLeft, Modifiers::NONE);
    assert_eq!(
        harness
            .document()
            .api::<styled::ChoiceApi<&str>>(tabs)
            .selected(),
        Some("Three")
    );
}
