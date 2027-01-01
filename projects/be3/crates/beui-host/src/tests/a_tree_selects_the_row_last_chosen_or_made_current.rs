use super::*;
use crate::primitives::Text;
use crate::reactive::*;
use crate::styled::*;
use crate::unstyled::CollectionItem;
use accesskit::{AriaCurrent, Role};

#[test]
fn a_tree_selects_the_row_last_chosen_or_made_current() {
    let _root = crate::reactive::RootScope::new();
    let current = create_signal(Some(0usize));
    let clicks = create_signal(Vec::new());
    let document = build_node(move || {
        view! {
            <Collection
                item={|key: usize| CollectionItem {
                    label: format!("row {key}"),
                    ..CollectionItem::default()
                }}
                current
                on_open={move |CollectionOpen { key, clicks: count, .. }: CollectionOpen<usize>| {
                    clicks.update(|clicks| clicks.push((key, count)));
                }}
            >||
                <CollectionTree
                    depth={|_| 0}
                    keys={vec![0usize, 1, 2]}
                    entry_test_id={|key: usize| format!("tree.{key}")}
                >|row: CollectionEntryHandle<usize>|
                    <Text>{create_memo(move || format!("row {}", row.key.get()))}</Text>
                </CollectionTree>
            </Collection>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let marked = |harness: &Harness| {
        let rows: Vec<_> = harness
            .accessible()
            .into_iter()
            .filter(|node| node.role() == Role::TreeItem)
            .collect();
        let selected: Vec<usize> = (0..3)
            .filter(|row| rows[*row].is_selected() == Some(true))
            .collect();
        let current: Vec<usize> = (0..3)
            .filter(|row| rows[*row].aria_current() == Some(AriaCurrent::True))
            .collect();
        (selected, current)
    };
    assert_eq!(marked(&harness), (vec![0], vec![0]));

    let row = harness.document().find_test_id("tree.1.row").unwrap();
    let at = harness.center(row);
    harness.click(at);
    harness.frame(Vec::new());
    assert_eq!(
        marked(&harness),
        (vec![1], vec![0]),
        "a row that opens nothing is selected, and what is open stays current"
    );

    harness.key(Key::ArrowDown, Modifiers::NONE);
    harness.frame(Vec::new());
    assert_eq!(
        marked(&harness).0,
        vec![1],
        "an arrow key moves the focus alone"
    );

    current.set(Some(2));
    harness.frame(Vec::new());
    assert_eq!(
        marked(&harness),
        (vec![2], vec![2]),
        "what is made current is selected"
    );

    harness.click(at);
    harness.key(Key::ArrowDown, Modifiers::NONE);
    harness.key(Key::Space, Modifiers::NONE);
    harness.key(Key::Enter, Modifiers::NONE);
    assert_eq!(
        clicks.get_untracked(),
        [(1, 1), (1, 2), (2, 1), (2, 0)],
        "a second click counts as two, and Enter as none"
    );
}
