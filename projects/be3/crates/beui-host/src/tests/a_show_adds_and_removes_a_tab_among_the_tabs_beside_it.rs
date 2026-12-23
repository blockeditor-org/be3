use super::*;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_show_adds_and_removes_a_tab_among_the_tabs_beside_it() {
    let _root = crate::reactive::RootScope::new();
    let tabs = NodeRef::new();
    let extra = create_signal(false);
    let (document, [_tabs]) = toolbar_of(move || {
        [view! {
            <Tabs
                @node_ref=&tabs
                options={view! {
                    <unstyled::ChoiceOption value="List" label="List" />
                    <Show value={extra}>
                        <unstyled::ChoiceOption value="Load" label="Load" />
                    </Show>
                    <unstyled::ChoiceOption value="Name" label="Name" />
                }}
                selected="List"
            />
        }]
    });
    let tabs = tabs.get();
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());

    assert_eq!(
        labels(&harness),
        vec!["List".to_owned(), "Name".to_owned()],
        "a hidden show puts no tab between the tabs written around it"
    );

    extra.set(true);
    harness.frame(Vec::new());

    assert_eq!(
        labels(&harness),
        vec!["List".to_owned(), "Load".to_owned(), "Name".to_owned()],
        "the tab a show builds keeps its place among the tabs written around it"
    );

    let third = text_rects(&harness)[2].1.expect("the third tab shows");
    harness.click(third.center());
    harness.frame(Vec::new());
    assert_eq!(
        harness.document().api::<ChoiceApi<&str>>(tabs).selected(),
        Some("Name"),
        "a tab after a shown one still selects its own value"
    );
}

fn labels(harness: &Harness) -> Vec<String> {
    let texts = text_rects(harness);
    texts.into_iter().map(|(label, _)| label).collect()
}
