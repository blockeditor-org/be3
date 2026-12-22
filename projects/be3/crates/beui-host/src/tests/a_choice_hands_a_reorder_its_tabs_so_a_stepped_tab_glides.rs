use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::styled::Reorder;
use crate::unstyled::{
    Choice, ChoiceKind, ChoiceOption, ChoiceOptionHandle, ReorderEntry, ReorderEntryHandle,
    ReorderHandle, ReorderMove,
};

/// The dock's tab strip, in small: a `Choice` whose buttons are placed in `ReorderEntry`s, by
/// a `ForEach` that hands the `Reorder` its rows.
#[test]
fn a_choice_hands_a_reorder_its_tabs_so_a_stepped_tab_glides() {
    let _root = RootScope::new();
    let keys = create_signal(vec![0_usize, 1, 2]);
    let held = StoredCell::new(None::<ReorderHandle<usize, usize>>);
    let document = build_node(move || {
        view! {
            <Reorder
                value={keys}
                direction=Direction::Horizontal
                payload={Func::new(|key: usize| Some(key))}
                preview={|key: usize| view! {
                    <Frame width={TAB_WIDTHS[key]} height=24.0 />
                }}
                on_move={move |moved: ReorderMove<usize, usize>| keys.update(|keys| {
                    keys.retain(|key| *key != moved.payload);
                    keys.insert(moved.index, moved.payload);
                })}
            >|reorder: ReorderHandle<usize, usize>| {
                held.set(Some(reorder));
                let order = reorder.order;
                view! {
                    <Choice values={order} kind=ChoiceKind::Tabs>
                        <List direction=Direction::Horizontal spacing=4.0>
                            <ForEach value={order} handle={reorder.rows}>|key: usize|
                                <ReorderEntry reorder item=key>|_: ReorderEntryHandle|
                                    <ChoiceOption
                                        value=key
                                        label={format!("Tab {key}")}
                                    >|_: ChoiceOptionHandle|
                                        <Frame
                                            @test_id={format!("tab.{key}")}
                                            width={TAB_WIDTHS[key]}
                                            height=24.0
                                        />
                                    </ChoiceOption>
                                </ReorderEntry>
                            </ForEach>
                        </List>
                    </Choice>
                }
            }</Reorder>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let reorder = held.get().expect("the reorder handed its handle");
    assert_eq!(
        reorder.rows.nodes_of(&1).len(),
        1,
        "the reorder is told the item each tab built"
    );
    let was = tab_left(&harness, 2);

    assert!(reorder.step(2, -2), "a step moves the last tab first");
    harness.frame(Vec::new());
    assert_eq!(keys.get_untracked(), [2, 0, 1]);
    assert_eq!(
        tab_left(&harness, 2),
        was,
        "the first frame after the step paints the tab where it was"
    );
    harness.settle();
    assert_eq!(tab_left(&harness, 2), 0.0, "and it glides to its new place");
}
