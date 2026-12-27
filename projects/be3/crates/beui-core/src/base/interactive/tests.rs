use super::*;
use beui_types::ItemSize;

mod a_field_put_elsewhere_while_out_of_the_tree_is_in_the_keepers_it_comes_to;
mod a_keeper_removed_keeps_nothing_of_what_was_in_it;
mod a_root_that_keeps_the_focus_or_no_longer_does_is_heard;
mod what_is_typed_into_finds_its_keepers_again_only_when_they_may_have_changed;

fn keeper(document: &mut Document) -> NodeOf<InteractiveNode> {
    let keeper = document.create_interactive(false);
    document.set_interactive_press_focus(keeper, false);
    keeper
}

fn field(document: &mut Document) -> NodeOf<InteractiveNode> {
    let field = document.create_interactive(true);
    document.set_interactive_on_text(field, Callback::new(|_: String| {}));
    field
}

fn asked(document: &Document, typed_into: NodeId) -> Vec<NodeId> {
    document.press_keeps_focus(WindowId::MAIN);
    let held = document.press_focus.borrow();
    let above = held.typed_into[&typed_into].as_ref();
    above.expect("it is in the tree").keepers.clone()
}

fn holds(document: &Document, typed_into: NodeId) -> bool {
    let held = document.press_focus.borrow();
    held.moves == document.arena.moves() && held.typed_into[&typed_into].is_some()
}
