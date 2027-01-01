use super::*;
use crate::reactive::*;
use crate::styled::{Collection, CollectionEntryHandle, CollectionTree, ItemMenu, Text};
use crate::unstyled::CollectionItem;

#[test]
fn a_tree_rows_more_button_opens_its_menu_below_itself_and_a_right_click_opens_it_too() {
    let _root = crate::reactive::RootScope::new();
    let chosen = create_signal(Vec::<usize>::new());
    let document = build_node(move || {
        view! {
            <Collection
                item={|row: usize| CollectionItem {
                    label: format!("Row {row}"),
                    ..CollectionItem::default()
                }}
                menu={move |row: usize| Some(ItemMenu::new(move || view! {
                    <unstyled::MenuItem
                        label="Rename"
                        @test_id={"tree.menu.rename".to_owned()}
                        on_click={move || chosen.update(|chosen| chosen.push(row))}
                    />
                    <unstyled::MenuItem label="Delete" />
                }))}
            >||
                <CollectionTree
                    depth={|_| 0}
                    keys={vec![0usize, 1]}
                    entry_test_id={|row: usize| format!("tree.{row}")}
                >|face: CollectionEntryHandle<usize>|
                    <Text>{create_memo(move || format!("Row {}", face.key.get()))}</Text>
                </CollectionTree>
            </Collection>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let more = harness.rect(harness.find("tree.0.more"));
    harness.click(more.center());
    harness.settle();
    let rename = harness.rect(harness.find("tree.menu.rename"));
    assert!(
        rename.top() >= more.bottom() - 0.5,
        "the menu hangs below the button that opened it, at {rename:?} for {more:?}"
    );
    harness.click(rename.center());
    harness.settle();
    assert_eq!(chosen.get_untracked(), vec![0]);

    let row = harness.rect(harness.find("tree.1.row"));
    let at = row.center();
    harness.frame(vec![Input::PointerMoved(at)]);
    harness.frame(vec![Input::PointerButton {
        pos: at,
        button: PointerButton::Secondary,
        pressed: true,
    }]);
    harness.frame(vec![Input::PointerButton {
        pos: at,
        button: PointerButton::Secondary,
        pressed: false,
    }]);
    harness.settle();
    let rename = harness.rect(harness.find("tree.menu.rename"));
    harness.click(rename.center());
    harness.settle();
    assert_eq!(chosen.get_untracked(), vec![0, 1]);

    // On the row whose More button has its menu open, a right click closes that and the next opens
    // the row's one menu at the pointer, which the button does not say it opened.
    let expanded = |harness: &Harness| {
        let nodes = harness.accessible();
        let more = nodes
            .iter()
            .find(|node| node.author_id() == Some("tree.0.more"));
        more.expect("the More button is described").is_expanded()
    };
    harness.click(more.center());
    harness.settle();
    assert_eq!(expanded(&harness), Some(true));
    let row = harness.rect(harness.find("tree.0.row"));
    let at = Pos2::new(row.left() + 20.0, row.center().y);
    for pressed in [true, false, true, false] {
        harness.frame(vec![
            Input::PointerMoved(at),
            Input::PointerButton {
                pos: at,
                button: PointerButton::Secondary,
                pressed,
            },
        ]);
    }
    harness.settle();
    assert_eq!(
        harness.document().find_test_ids("tree.menu.rename").len(),
        1
    );
    let moved = harness.rect(harness.find("tree.menu.rename"));
    assert!(
        moved.left() < more.left() && moved.top() >= at.y - 0.5,
        "the menu lies at the pointer, at {moved:?} for {at:?}"
    );
    assert_eq!(expanded(&harness), Some(false));
}
