use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::{
    CollectionApi, CollectionEntriesHandle, CollectionEntryHandle, CollectionItem,
};

const MARGIN: f32 = 40.0;

#[test]
fn a_tree_row_decides_which_part_of_it_is_clickable() {
    let _root = crate::reactive::RootScope::new();
    let chosen = create_signal::<Vec<usize>>(Vec::new());
    let tree = NodeRef::new();
    let document = build_node(move || {
        let item = |key: usize| CollectionItem {
            label: format!("row {key}"),
            ..CollectionItem::default()
        };
        view! {
            <unstyled::Collection
                @node_ref=&tree
                item
                on_open={move |CollectionOpen { key, .. }: CollectionOpen<usize>| chosen.update(|chosen| chosen.push(key))}
            >||
                <unstyled::CollectionTree
                    depth={|_| 0}
                    keys={vec![0usize, 1]}
                >|rows: CollectionEntriesHandle<usize>|
                    <List spacing=0.0>
                        <ForEach value={rows.keys} handle={rows.entries}>|key: usize|
                            <unstyled::CollectionEntry
                                entry_key={key}
                            >|_: CollectionEntryHandle<usize>|
                                <List
                                    direction=Direction::Horizontal
                                    align=Align::Center
                                    spacing=0.0
                                >
                                    <ListItem length=MARGIN>
                                        <Frame />
                                    </ListItem>
                                    <ListItem grow=1.0>
                                        <unstyled::CollectionEntryArea>
                                            <Text @test_id={format!("name.{key}")}>
                                                {format!("row {key}")}
                                            </Text>
                                        </unstyled::CollectionEntryArea>
                                    </ListItem>
                                </List>
                            </unstyled::CollectionEntry>
                        </ForEach>
                    </List>
                </unstyled::CollectionTree>
            </unstyled::Collection>
        }
    });

    let tree = tree.get();
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let name = harness.document().find_test_id("name.0").expect("the name");
    let row = harness.rect(name);

    harness.click(Pos2::new(row.left() - MARGIN / 2.0, row.center().y));
    harness.frame(Vec::new());

    assert!(
        chosen.with_untracked(|chosen| chosen.is_empty()),
        "the margin the row left outside its own catcher must not select it"
    );
    assert_eq!(
        harness
            .document()
            .api::<CollectionApi<usize>>(tree)
            .focused(),
        Some(0),
        "pressing anywhere in the row still moves the tree's focus to it"
    );

    harness.click(row.center());
    harness.frame(Vec::new());

    assert_eq!(
        chosen.get_untracked(),
        [0],
        "the part the row made clickable selects"
    );
}
