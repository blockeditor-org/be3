use super::*;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn clicking_a_segment_selects_it() {
    let _root = crate::reactive::RootScope::new();
    let reported = create_signal("List");
    let (document, [segments]) = toolbar_of(|| {
        [view! {
            <SegmentedControl
                options={view! {
                    <unstyled::ChoiceItem value="List" label="List" />
                    <unstyled::ChoiceItem value="Load" label="Load" />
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
            .api::<styled::ChoiceApi<&str>>(segments)
            .selected(),
        Some("List")
    );

    let second = text_rects(&harness)[1].1.expect("the second segment shows");
    harness.click(second.center());
    harness.frame(Vec::new());

    assert_eq!(
        harness
            .document()
            .api::<styled::ChoiceApi<&str>>(segments)
            .selected(),
        Some("Load")
    );
    assert_eq!(reported.get_untracked(), "Load");
}
