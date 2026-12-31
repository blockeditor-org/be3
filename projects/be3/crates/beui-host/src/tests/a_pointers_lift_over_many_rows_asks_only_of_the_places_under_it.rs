use super::*;
use crate::primitives::Text;
use crate::reactive::*;
use crate::styled::Frame;
use crate::styled::*;

/// Lifting a row with the mouse asks where it may go only where the pointer is, however many
/// rows there are; the keyboard steps between the places, so its lift asks once of each.
#[test]
fn a_pointers_lift_over_many_rows_asks_only_of_the_places_under_it() {
    const ROWS: usize = 60;
    let _root = crate::reactive::RootScope::new();
    let (asked, lifted) = (StoredCell::new(0usize), StoredCell::new(0usize));
    let drops = RowDrops::new(
        move |_: &usize| {
            lifted.set(lifted.get() + 1);
            move |_: &RowDrop<usize>| {
                asked.set(asked.get() + 1);
                true
            }
        },
        |_: usize, _: RowDrop<usize>| {},
    );
    let keys = create_signal((0..ROWS).collect::<Vec<_>>());
    let document = build_node(move || {
        view! {
            <Frame width={Size::Custom(300.0)} height={Size::Custom(4000.0)}>
                <Collection
                    item={|key: usize| CollectionItem {
                        label: format!("row {key}"),
                        ..CollectionItem::default()
                    }}
                    drag={|keys: Vec<usize>| Some(crate::drag::Carry::new(keys[0]))}
                    drops={vec![drops.clone()]}
                >||
                    <CollectionTree
                        depth={|_| 0}
                        keys={keys}
                        entry_test_id={|key: usize| format!("row.{key}")}
                    >|row: CollectionEntryHandle<usize>|
                        <Text>{create_memo(move || format!("row {}", row.key.get()))}</Text>
                    </CollectionTree>
                </Collection>
            </Frame>
        }
    });
    let mut harness = Harness::sized(document, Vec2::new(400.0, 4000.0));
    harness.settle();
    let row = harness
        .document()
        .find_test_id("row.30.row")
        .expect("the row");
    let at = harness.rect(row).center();
    harness.down(at, PointerButton::Primary);
    harness.hover(at + Vec2::new(0.0, 10.0));
    assert_eq!(lifted.get(), 1, "it is lifted");
    assert!(
        asked.get() <= 12,
        "{} asked of {ROWS} rows for one place",
        asked.get()
    );
    harness.key(Key::Escape, Modifiers::NONE);
}
