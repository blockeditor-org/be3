use super::*;
use crate::reactive::*;
use crate::styled::*;
use crate::unstyled::CollectionItem;

#[test]
fn a_row_held_where_the_selection_bar_comes_up_scrolls_clear_of_it() {
    let _root = crate::reactive::RootScope::new();
    let selected = create_signal(Vec::<usize>::new());
    let document = build_node(move || {
        view! {
            <Collection
                item={|key: usize| CollectionItem {
                    label: format!("item {key}"),
                    ..CollectionItem::default()
                }}
                selected={create_memo(move || selected.get())}
                on_select={selected}
            >||
                <Scroll>
                    <CollectionList
                        keys={(0..40).collect::<Vec<usize>>()}
                        entry_test_id={|key: usize| format!("item.{key}")}
                    />
                </Scroll>
            </Collection>
        }
    });
    let mut harness = Harness::sized(document, Vec2::new(300.0, 300.0));
    harness.settle();
    let last = (0..40)
        .map(|key| harness.find(&format!("item.{key}")))
        .rfind(|row| harness.rect(*row).bottom() <= 300.0)
        .unwrap();
    let at = harness.center(last);
    harness.touch(TouchPhase::Start, at);
    harness.advance(crate::input::LONG_PRESS_DELAY);
    harness.settle();
    let bar = harness
        .rect(harness.find("collection.selection.done"))
        .top();
    assert!(at.y > bar, "the bar is where the row was held");
    let row = harness.rect(last);
    assert!(row.bottom() <= bar, "the row at {row:?} is under {bar}");
    harness.touch(TouchPhase::End, at);
}
