use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::styled::{Button, Checkbox};

#[test]
fn a_control_in_a_collections_entry_keeps_its_press_from_the_entry() {
    let _root = RootScope::new();
    let clicks = create_signal(0);
    let checked = create_signal(false);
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
                                @test_id={move || format!("row.{}.hide", row.key.get())}
                                on_click={move || clicks.update(|clicks| *clicks += 1)}
                            />
                            <Checkbox
                                label="Done"
                                @test_id={move || format!("row.{}.done", row.key.get())}
                                checked
                            />
                            <Interactive press_focus=false>
                                <Button
                                    label="Clear"
                                    @test_id={move || format!("row.{}.clear", row.key.get())}
                                    on_click={move || clicks.update(|clicks| *clicks += 1)}
                                />
                            </Interactive>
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

    harness.click(harness.center(harness.find("row.1.done")));
    harness.settle();
    assert!(checked.get_untracked());
    let focused = harness.document().input().focused();
    harness.click(harness.center(harness.find("row.1.clear")));
    harness.settle();
    assert_eq!(clicks.get_untracked(), 2);
    assert_eq!(
        harness.document().input().focused(),
        focused,
        "what is around a control still decides whether pressing it takes the focus"
    );
    assert_eq!(opened.get_untracked(), Vec::<usize>::new());

    let row = harness.rect(harness.find("row.1")).min + Vec2::new(10.0, 10.0);
    harness.click(row);
    harness.settle();
    assert_eq!(opened.get_untracked(), [1]);
}
