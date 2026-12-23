use super::*;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_show_adds_and_removes_a_segment_among_those_beside_it() {
    let _root = crate::reactive::RootScope::new();
    let segments = NodeRef::new();
    let extra = create_signal(false);
    let (document, [_tabs]) = toolbar_of(move || {
        [view! {
            <SegmentedControl
                @node_ref=&segments
                options={view! {
                    <unstyled::ChoiceItem value="List" label="List" />
                    <Show value={extra}>
                        <unstyled::ChoiceItem value="Load" label="Load" />
                    </Show>
                    <unstyled::ChoiceItem value="Name" label="Name" />
                }}
                selected="List"
            />
        }]
    });
    let segments = segments.get();
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());

    assert_eq!(
        labels(&harness),
        vec!["List".to_owned(), "Name".to_owned()],
        "a hidden show puts no segment between the segments written around it"
    );

    extra.set(true);
    harness.frame(Vec::new());

    assert_eq!(
        labels(&harness),
        vec!["List".to_owned(), "Load".to_owned(), "Name".to_owned()],
        "the segment a show builds keeps its place among the segments written around it"
    );

    let third = text_rects(&harness)[2].1.expect("the third segment shows");
    harness.click(third.center());
    harness.frame(Vec::new());
    assert_eq!(
        harness
            .document()
            .api::<ChoiceApi<&str>>(segments)
            .selected(),
        Some("Name"),
        "a segment after a shown one still selects its own value"
    );
}

fn labels(harness: &Harness) -> Vec<String> {
    let texts = text_rects(harness);
    texts.into_iter().map(|(label, _)| label).collect()
}
