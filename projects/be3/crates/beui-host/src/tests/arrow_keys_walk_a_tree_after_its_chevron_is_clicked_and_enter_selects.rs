use super::*;
use crate::primitives::Text;
use crate::reactive::*;
use crate::styled::*;
use crate::unstyled::CollectionItem;

#[test]
fn arrow_keys_walk_a_tree_after_its_chevron_is_clicked_and_enter_selects() {
    let _root = crate::reactive::RootScope::new();
    let chosen = create_signal::<Vec<usize>>(Vec::new());
    let tree = ComponentRef::new();
    let document = build_node(move || {
        let expanded = create_signal(true);
        let keys = create_memo(move || match expanded.get() {
            true => vec![0usize, 1, 2],
            false => vec![0usize],
        });
        let item = move |key: usize| CollectionItem {
            label: format!("row {key}"),
            expandable: key == 0,
            expanded: expanded.get(),
            ..CollectionItem::default()
        };
        view! {
            <Collection
                api=tree
                item
                on_open={move |CollectionOpen { key, .. }: CollectionOpen<usize>| chosen.update(|chosen| chosen.push(key))}
            >||
                <CollectionTree
                    keys
                    depth={|key: usize| usize::from(key > 0)}
                    entry_test_id={|key: usize| format!("tree.{key}")}
                    on_expand={move |(_, open): (usize, bool)| expanded.set(open)}
                >|row: CollectionEntryHandle<usize>|
                    <Text>{create_memo(move || format!("row {}", row.key.get()))}</Text>
                </CollectionTree>
            </Collection>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let chevron = |harness: &Harness| {
        let chevron = harness
            .document()
            .find_test_id("tree.0.chevron")
            .expect("the chevron");
        harness.center(chevron)
    };

    let at = chevron(&harness);
    harness.click(at);
    harness.frame(Vec::new());
    let at = chevron(&harness);
    harness.click(at);
    harness.frame(Vec::new());

    assert_eq!(
        tree.get().focused(),
        Some(0),
        "clicking a chevron puts the keyboard on its row"
    );

    harness.key(Key::ArrowDown, Modifiers::NONE);
    harness.key(Key::ArrowDown, Modifiers::NONE);
    harness.frame(Vec::new());

    assert_eq!(
        tree.get().focused(),
        Some(2),
        "the arrow keys walk the rows"
    );
    assert!(
        chosen.with_untracked(|chosen| chosen.is_empty()),
        "walking the rows selects none of them"
    );

    harness.key(Key::Enter, Modifiers::NONE);
    harness.frame(Vec::new());

    assert_eq!(
        chosen.get_untracked().as_slice(),
        [2],
        "Enter selects the row the keyboard is on"
    );
}
