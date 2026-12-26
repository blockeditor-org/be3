use beui::styled::Root;

use super::*;

thread_local! {
    static ADD: Cell<Option<Callback<Uuid>>> = const { Cell::new(None) };
}

struct Adding;

#[component]
impl BeuiRoot for Adding {
    #[component]
    fn View(editor: Editor) -> Root {
        let button = NodeRef::new();
        ADD.set(Some(Callback::new(move |parent: Uuid| {
            editor.pick_block(
                be_sdk_beui::BlockFilter {
                    name: "Block".to_owned(),
                    block_types: Vec::new(),
                    excluded: vec![parent.into_bytes()],
                    templates: false,
                    place: None,
                },
                button,
                |_| {},
            );
        })));
        view! {
            <Root>
                <Button @node_ref=&button label="References" />
            </Root>
        }
    }
}

fn picks_for(test: &BeuiTest<Adding>) -> Option<Uuid> {
    let be_sdk_api::ChildContent::Picker { filter, .. } = test.placed_picker()?.content else {
        unreachable!("placed_picker finds only a picker");
    };
    Some(Uuid::from_bytes(filter.excluded[0]))
}

#[test]
fn a_pick_for_another_block_at_the_same_button_opens_in_the_first_ones_place() {
    let mut test = BeuiTest::<Adding>::editing(Uuid::new_v4());
    test.settle();
    let add = ADD.get().expect("the editor was built");
    let (first, second) = (Uuid::from_u128(1), Uuid::from_u128(2));

    add.call(first);
    test.settle();
    assert_eq!(picks_for(&test), Some(first));

    add.call(second);
    test.settle();
    assert_eq!(
        picks_for(&test),
        Some(second),
        "asking for another block's pick is not asking for the open one again"
    );

    add.call(second);
    test.settle();
    assert_eq!(
        picks_for(&test),
        None,
        "asking again for the open pick closes it"
    );
}

test_editor!(Adding);
