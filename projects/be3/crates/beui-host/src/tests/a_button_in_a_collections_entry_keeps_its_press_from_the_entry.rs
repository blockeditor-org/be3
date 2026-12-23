use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::styled::Button;

#[test]
fn a_button_in_a_collections_entry_keeps_its_press_from_the_entry() {
    let _root = RootScope::new();
    let clicks = create_signal(0);
    let opened = create_signal(Vec::<usize>::new());
    let document = build_node(move || {
        view! {
            <Frame width=300.0 height=200.0>
                <Collection
                    item={|key: usize| CollectionItem {
                        label: format!("row {key}"),
                        ..CollectionItem::default()
                    }}
                    on_open={move |open: CollectionOpen<usize>| opened.update(|opened| opened.push(open.key))}
                >||
                    <CollectionList
                        keys={vec![0usize, 1]}
                        entry_test_id={|key: usize| format!("row.{key}")}
                    >|row: CollectionEntryHandle<usize>|
                        <List direction=Direction::Horizontal align=Align::Center spacing=0.0>
                            <Frame width=80.0 height=40.0 />
                            <Button
                                label="Hide"
                                @test_id={format!("row.{}.hide", row.key)}
                                on_click={move || clicks.update(|clicks| *clicks += 1)}
                            />
                        </List>
                    </CollectionList>
                </Collection>
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let button = harness.center(harness.find("row.1.hide"));
    harness.click(button);
    harness.settle();
    assert_eq!(clicks.get_untracked(), 1);
    assert_eq!(opened.get_untracked(), Vec::<usize>::new());

    let row = harness.rect(harness.find("row.1")).min + Vec2::new(10.0, 10.0);
    harness.click(row);
    harness.settle();
    assert_eq!(opened.get_untracked(), [1]);
}
