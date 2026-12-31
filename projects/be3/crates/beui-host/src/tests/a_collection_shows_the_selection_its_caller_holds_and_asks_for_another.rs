use super::*;
use crate::reactive::*;
use crate::styled::*;

/// What its rows do not show stays selected with what a person adds, and goes with what they pick
/// alone.
#[test]
fn a_collection_shows_the_selection_its_caller_holds_and_asks_for_another() {
    let _root = crate::reactive::RootScope::new();
    let held = create_signal(vec![1usize, 7]);
    let asked = create_signal(Vec::<Vec<usize>>::new());
    let keys = create_signal(vec![0usize, 1, 2, 3]);
    let document = build_node(move || {
        view! {
            <Collection
                item={|key: usize| CollectionItem {
                    label: format!("row {key}"),
                    ..CollectionItem::default()
                }}
                selected={create_memo(move || held.get())}
                on_select={move |keys: Vec<usize>| asked.update(|asked| asked.push(keys))}
            >||
                <CollectionList
                    keys
                    entry_test_id={|key: usize| format!("row.{key}")}
                />
            </Collection>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    keys.set(vec![0, 1, 2]);
    harness.frame(Vec::new());
    assert_eq!(asked.get_untracked(), Vec::<Vec<usize>>::new());

    let row = harness.center(harness.find("row.2"));
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    };
    harness.frame(vec![crate::Input::Modifiers(ctrl)]);
    harness.click(row);
    assert_eq!(asked.get_untracked(), [vec![1, 2, 7]]);
    harness.click(row);
    assert_eq!(
        asked.get_untracked()[1..],
        [vec![1, 2, 7]],
        "it was not given"
    );
    held.set(vec![1, 2, 7]);
    harness.click(row);
    assert_eq!(asked.get_untracked()[2..], [vec![1, 7]]);
    harness.frame(vec![crate::Input::Modifiers(Modifiers::NONE)]);
    harness.click(row);
    assert_eq!(asked.get_untracked()[3..], [vec![2]]);
}
