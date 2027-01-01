use super::*;
use crate::reactive::*;
use crate::styled::*;
use crate::styled::{List, Text};
use crate::{PreferenceLayer, PreferenceSource, TextScale};

/// Every text in one of the named sizes is as many times larger as the person has their system
/// show text, a row that holds it as much taller, and one drawn at a size of its own (text in a
/// zoomed world) stays as it is. One that is large already grows by as many points as usual text does.
#[test]
fn text_follows_the_systems_text_size_and_what_holds_it_grows() {
    let _root = crate::reactive::RootScope::new();
    let (named, own, large) = (NodeRef::new(), NodeRef::new(), NodeRef::new());
    let document = build_node(move || {
        view! {
            <List spacing=Space::None>
                <Text @node_ref=&named>"A line of text"</Text>
                <Text @node_ref=&own size=TextSize::Custom(TextSize::Body.px())>
                    "A line of text"
                </Text>
                <Text @node_ref=&large size=TextSize::Display>"Large"</Text>
                <ListItem grow=1.0>
                    <Collection
                        item={|key: usize| CollectionItem {
                            label: format!("row {key}"),
                            ..CollectionItem::default()
                        }}
                    >||
                        <CollectionTree
                            depth={|_| 0}
                            keys={create_signal(vec![0usize, 1])}
                            entry_test_id={|key: usize| format!("tree.{key}")}
                        >|row: CollectionEntryHandle<usize>|
                            <Text>{create_memo(move || format!("row {}", row.key.get()))}</Text>
                        </CollectionTree>
                    </Collection>
                </ListItem>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    let mut heights = |scale: f32| {
        harness.context().preferences().set_layer(
            PreferenceSource::System,
            PreferenceLayer {
                system_text: Some(TextScale::new(scale)),
                ..PreferenceLayer::EMPTY
            },
        );
        harness.settle();
        let row = harness.find("tree.0.row");
        [named.get(), own.get(), row, large.get()].map(|node| harness.rect(node).height())
    };

    let [text, own, row, large] = heights(1.0);
    assert!(
        own < text,
        "text of a size of its own has the font's own lines: {own} to {text}"
    );
    let [larger, unmoved, taller, damped] = heights(2.0);
    assert!(
        (larger - 2.0 * text).abs() <= 1.0,
        "twice as large: {text} to {larger}"
    );
    assert!(
        damped > large && damped < 1.5 * large,
        "a heading does not double: {large} to {damped}"
    );
    assert_eq!(unmoved, own, "a size of its own");
    // It has room for text of 16 as it is, and this is 28.
    assert_eq!(taller, 1.75 * row, "a row holds its text");
    assert_eq!(heights(1.0), [text, own, row, large], "and back");
}
