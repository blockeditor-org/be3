use super::*;
use crate::primitives::*;
use crate::reactive::*;

/// Three entries beside each other, each with a menu button at its end.
#[test]
fn a_collection_side_by_side_is_walked_along_and_parts_sideways() {
    let _root = RootScope::new();
    let opened = create_signal(Vec::<usize>::new());
    let dropped = create_signal(Vec::<RowDrop<usize>>::new());
    let document = build_node(move || {
        view! {
            <Frame width=600.0 height=100.0>
                <Collection
                    item={|key: usize| CollectionItem {
                        label: format!("slide {key}"),
                        ..CollectionItem::default()
                    }}
                    on_open={move |open: CollectionOpen<usize>| opened.update(|opened| opened.push(open.key))}
                    menu={|key: usize| {
                        Some(crate::styled::ItemMenu::new(move || Children::from(view! {
                            <MenuItem label={format!("Copy {key}")} />
                        })))
                    }}
                    drag={|keys: Vec<usize>| Some(crate::drag::Carry::new(keys[0]))}
                    drops={vec![RowDrops::new(
                        |_: &usize| |drop: &RowDrop<usize>| matches!(drop, RowDrop::Among { .. }),
                        move |_: usize, drop| dropped.update(|dropped| dropped.push(drop)),
                    )]}
                >||
                    <CollectionList
                        keys={vec![0usize, 1, 2]}
                        direction=Direction::Horizontal
                        entry_test_id={|key: usize| format!("slide.{key}")}
                    >|slide: CollectionEntryHandle<usize>|
                        <List direction=Direction::Horizontal align=Align::Center spacing=0.0>
                            <Frame width=80.0 height=40.0 />
                            <CollectionEntryMenuButton
                                @test_id={move || format!("slide.{}.more", slide.key.get())}
                            />
                        </List>
                    </CollectionList>
                </Collection>
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let button =
        |harness: &Harness, key: usize| harness.rect(harness.find(&format!("slide.{key}.more")));
    let rested = [0, 1, 2].map(|key| button(&harness, key));
    assert!(rested[0].right() < rested[1].left() && rested[0].top() == rested[1].top());

    harness.key(Key::Tab, Modifiers::NONE);
    harness.key(Key::ArrowRight, Modifiers::NONE);
    harness.key(Key::Enter, Modifiers::NONE);
    assert_eq!(opened.get_untracked(), [1], "Right goes to the next one");

    let from = harness.center(harness.find("slide.0")) - Vec2::new(30.0, 0.0);
    let second = harness.rect(harness.find("slide.1"));
    let past = second.center() + Vec2::new(10.0, 0.0);
    harness.down(from, PointerButton::Primary);
    harness.hover(from + Vec2::new(12.0, 0.0));
    harness.hover(past);
    harness.settle();
    assert_eq!(button(&harness, 1), rested[1], "what it passed stays");
    let parted = button(&harness, 2);
    assert!(
        parted.left() > rested[2].left() + 80.0 && parted.top() == rested[2].top(),
        "what it would land before moves along the line, {:?} -> {parted:?}",
        rested[2]
    );
    harness.up(past, PointerButton::Primary);
    harness.settle();
    assert_eq!(
        dropped.get_untracked(),
        [RowDrop::Among {
            parent: None,
            after: Some(1)
        }]
    );

    harness.click(button(&harness, 2).center());
    harness.settle();
    assert!(
        find_text(
            harness.document(),
            harness.document().root().expect("a document has a root"),
            "Copy 2",
            Match::Exact
        )
        .is_some(),
        "the button at its end opens its menu"
    );
}
