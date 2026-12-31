use super::*;
use crate::reactive::*;
use crate::styled::*;

/// As in a list of layers, whose current one is the only one selected and none is where several are.
#[test]
fn shift_selects_on_from_the_same_row_where_the_one_selected_is_the_current_one() {
    let _root = crate::reactive::RootScope::new();
    let selected = create_signal(Vec::<usize>::new());
    let document = build_node(move || {
        view! {
            <Collection
                item={|key: usize| CollectionItem {
                    label: format!("row {key}"),
                    ..CollectionItem::default()
                }}
                current={create_memo(move || selected.with(|selected| match selected[..] {
                    [one] => Some(one),
                    _ => None,
                }))}
                selected={create_memo(move || selected.get())}
                on_select={selected}
            >||
                <CollectionList
                    keys={(0usize..6).collect::<Vec<_>>()}
                    entry_test_id={|key: usize| format!("row.{key}")}
                />
            </Collection>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let mut click = |row: usize, held: Modifiers| {
        let at = harness.center(harness.find(&format!("row.{row}")));
        harness.frame(vec![crate::Input::Modifiers(held)]);
        harness.click(at);
        harness.settle();
        selected.get_untracked()
    };
    assert_eq!(click(1, Modifiers::NONE), [1]);
    assert_eq!(click(3, Modifiers::SHIFT), [1, 2, 3]);
    assert_eq!(click(5, Modifiers::SHIFT), [1, 2, 3, 4, 5]);
    assert_eq!(click(0, Modifiers::SHIFT), [0, 1]);
    selected.set(vec![4]);
    assert_eq!(
        click(5, Modifiers::SHIFT),
        [4, 5],
        "or from one chosen since"
    );
    click(1, Modifiers::NONE);
    click(3, Modifiers::SHIFT);
    selected.set(vec![4, 5]);
    assert_eq!(
        click(2, Modifiers::SHIFT),
        [2],
        "but from none that is selected no more"
    );
}
