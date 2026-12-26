use super::*;
use crate::reactive::*;
use crate::styled::*;

#[component]
fn Named(name: &'static str) -> NodeId {
    view! {
        <SettingsRow label=name @test_id=name />
    }
}

#[test]
fn a_grouped_section_rules_between_the_rows_it_shows() {
    let _root = crate::reactive::RootScope::new();
    let first = create_signal(true);
    let names = create_signal(vec!["b", "c"]);
    let last = create_signal(false);
    let document = build_node(move || {
        view! {
            <Page>
                <Section grouped=true>
                    <Show value={first}>
                        <Named name="a" />
                    </Show>
                    <ForEach value={names}>|name: &'static str|
                        <Named name />
                    </ForEach>
                    <Show value={last}>
                        <Named name="d" />
                    </Show>
                </Section>
            </Page>
        }
    });
    let mut harness = Harness::new(document);
    // The rows shown, from the top, and whether there is a line above each.
    let mut rows = || {
        harness.frame(Vec::new());
        harness.frame(Vec::new());
        let mut shown: Vec<_> = ["a", "b", "c", "d"]
            .into_iter()
            .filter_map(|name| {
                let row = harness.document().find_test_id(name)?;
                Some((harness.rect(row), name))
            })
            .collect();
        shown.sort_by(|(a, _), (b, _)| a.top().total_cmp(&b.top()));
        let mut above = shown[0].0.top();
        shown
            .into_iter()
            .map(|(rect, name)| {
                let ruled = rect.top() > above;
                above = rect.bottom();
                (name, ruled)
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(rows(), [("a", false), ("b", true), ("c", true)]);

    first.set(false);
    assert_eq!(rows(), [("b", false), ("c", true)]);

    last.set(true);
    names.set(vec!["c", "b"]);
    assert_eq!(rows(), [("c", false), ("b", true), ("d", true)]);

    first.set(true);
    assert_eq!(
        rows(),
        [("a", false), ("c", true), ("b", true), ("d", true)]
    );

    first.set(false);
    names.set(Vec::new());
    assert_eq!(rows(), [("d", false)]);
}
