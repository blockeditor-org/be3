use std::cell::Cell;
use std::rc::Rc;

use super::*;
use crate::reactive::*;

#[test]
fn a_collection_asks_what_an_item_says_once_for_each_entry() {
    const ROWS: usize = 50;
    let _root = crate::reactive::RootScope::new();
    let asked = Rc::new(Cell::new(0));
    let document = build_node({
        let asked = asked.clone();
        move || {
            view! {
                <Collection
                    item={move |key: usize| {
                        asked.set(asked.get() + 1);
                        CollectionItem {
                            label: format!("row {key}"),
                            ..CollectionItem::default()
                        }
                    }}
                >||
                    <CollectionList keys={(0..ROWS).collect::<Vec<_>>()} />
                </Collection>
            }
        }
    });
    Harness::new(document).settle();
    assert_eq!(
        asked.get(),
        ROWS + 1,
        "once for each, and for the first as the Tab stop"
    );
}
