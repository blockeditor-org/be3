use be_sdk_beui::EditorExt;
use beui::styled::Root;

use super::*;

struct Adding;

#[component]
impl BeuiRoot for Adding {
    #[component]
    fn View(editor: Editor) -> Root {
        let button = NodeRef::new();
        let add = move || {
            let filter = be_sdk_beui::BlockFilter::default();
            editor.pick_block(filter, button, |_| {});
        };
        view! {
            <Root>
                <Button @node_ref=&button @test_id="add" label="Add" on_click={add} />
            </Root>
        }
    }
}

/// A picker's card goes once a kind of block is chosen, while that is being made: a press elsewhere
/// closes the card, and no longer the pick, whose block would lie nowhere.
#[test]
fn a_press_outside_leaves_a_block_picked_to_be_made() {
    let mut test = BeuiTest::<Adding>::editing(Uuid::new_v4());
    for (chosen, stays) in [(false, false), (true, true)] {
        test.settle();
        test.click("add");
        test.settle();
        let mut cards = vec![true];
        cards.extend(chosen.then_some(false));
        for card in cards {
            test.report_children(|_, status| {
                status.card = card;
                status.state.intrinsic = Some(be_sdk_api::Vec2::new(200.0, 100.0));
            });
            test.settle();
        }
        test.click(be_sdk_api::Pos2::new(5.0, 590.0));
        test.settle();
        assert_eq!(test.placed_picker().is_some(), stays, "chosen: {chosen}");
    }
}

test_editor!(Adding);
