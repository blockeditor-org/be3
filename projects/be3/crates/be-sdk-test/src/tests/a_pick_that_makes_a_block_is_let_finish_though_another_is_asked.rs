use be_sdk_beui::{BlockFilter, EditorExt, PickAnchor, PickedBlock};
use beui::Rect;

use super::*;

thread_local! {
    static PICKED: RefCell<Vec<(&'static str, Uuid)>> = const { RefCell::new(Vec::new()) };
}

struct Picks;

fn pick(editor: Editor, what: &'static str) {
    let filter = BlockFilter {
        name: what.to_owned(),
        ..BlockFilter::default()
    };
    editor.pick_block(filter, PickAnchor::Rect(Rect::ZERO), move |picked| {
        PICKED.with_borrow_mut(|all| all.push((what, picked.block_id)));
    });
}

#[component]
impl BeuiRoot for Picks {
    #[component]
    fn View(editor: Editor) -> Root {
        view! {
            <Root>
                <List spacing=Space::None>
                    <Button
                        label="First"
                        @test_id="first"
                        on_click={move || pick(editor, "first")}
                    />
                    <Button
                        label="Second"
                        @test_id="second"
                        on_click={move || pick(editor, "second")}
                    />
                </List>
            </Root>
        }
    }
}

fn picked(block_id: Uuid) -> be_sdk_beui::BlockPick {
    Ok(Some(PickedBlock {
        block_id,
        block_type: Uuid::nil(),
        linked: false,
        name: None,
        placed: None,
        at: None,
    }))
}

/// The block a picker is making is for the editor that asked: the picker is taken away only once it
/// answered, where one that makes nothing goes at once.
#[test]
fn a_pick_that_makes_a_block_is_let_finish_though_another_is_asked() {
    let mut test = BeuiTest::<Picks>::editing(Uuid::new_v4());
    test.settle();
    test.click("first");
    test.settle();
    let first = test.placed_picker().expect("the picker is placed").child;
    // The picker says that it answers a dismissal itself while it makes a block.
    test.report_children(|_, status| status.state.handles_dismiss = true);
    test.settle();

    test.click("second");
    test.settle();
    assert_eq!(
        test.take_child_dismissals(),
        [first],
        "it is asked to close"
    );
    let placed: Vec<_> = test.children().iter().map(|placed| placed.child).collect();
    assert!(
        placed.contains(&first) && placed.len() == 2,
        "both: {placed:?}"
    );

    let (made, chosen) = (Uuid::new_v4(), Uuid::new_v4());
    test.report_children(|placement, status| {
        status.state.handles_dismiss = false;
        if placement.child == first {
            status.picked = Some(picked(made));
        }
    });
    test.settle();
    assert_eq!(PICKED.take(), [("first", made)]);
    assert_eq!(
        test.children().len(),
        1,
        "the first is gone once it answered"
    );

    test.answer_picker(picked(chosen));
    test.settle();
    assert_eq!(PICKED.take(), [("second", chosen)]);
    assert!(test.children().is_empty());
}

test_editor!(Picks);
