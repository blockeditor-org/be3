use super::*;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn clicking_a_tab_selects_the_panel_it_names() {
    let _root = crate::reactive::RootScope::new();
    let reported = create_signal("List");
    let (document, [tabs]) = toolbar_of(|| {
        [view! {
            <Tabs
                options={view! {
                    <unstyled::ChoiceOption value="List" label="List" />
                    <unstyled::ChoiceOption value="Load" label="Load" />
                }}
                selected={reported}
            />
        }]
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());

    assert_eq!(
        harness
            .document()
            .api::<styled::ChoiceApi<&str>>(tabs)
            .selected(),
        Some("List")
    );

    let second = text_rects(&harness)[1].1.expect("the second tab shows");
    harness.click(second.center());
    harness.frame(Vec::new());

    assert_eq!(
        harness
            .document()
            .api::<styled::ChoiceApi<&str>>(tabs)
            .selected(),
        Some("Load")
    );
    assert_eq!(reported.get_untracked(), "Load");
}
