use be_sdk_beui::beui::{Key, Modifiers, NodeId};
use be_sdk_beui::beui::native::Document;
use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use be_type_example_counter::{Counter, CounterContent};
use uuid::Uuid;

use crate::root::BlockDebugRoot;

mod a_value_changed_in_place_reaches_the_block_as_an_edit;
mod an_edit_the_block_cannot_take_is_refused_and_says_why;
mod an_edit_to_the_block_shows_in_its_debug_view;
mod the_debug_view_shows_what_the_block_holds;
mod values_can_only_be_changed_after_the_warning_is_dismissed;

fn editor() -> BeuiTest<BlockDebugRoot> {
    let mut test = BeuiTest::editing(Uuid::from_u128(1));
    test.hold(None, CounterContent::default());
    test.edit::<CounterContent>(None, &Counter::add(3));
    test.run();
    test
}

/// The counter's value, `count 3`, under the content's document.
const COUNT: &str = "block-debug.content.3.1";

fn row(path: &str) -> String {
    format!("{path}.row")
}

/// Whether the row at `path` says `words`.
fn row_says(test: &BeuiTest<BlockDebugRoot>, path: &str, words: &str) -> bool {
    let document = test.document();
    document
        .find_test_id(&row(path))
        .is_some_and(|node| says_within(&document, node, words))
}

fn says(test: &BeuiTest<BlockDebugRoot>, words: &str) -> bool {
    let document = test.document();
    document
        .root()
        .is_some_and(|root| says_within(&document, root, words))
}

fn says_within(document: &Document, node: NodeId, words: &str) -> bool {
    document
        .arena
        .kind_of(node)
        .is_some_and(|text| document.text(text).contains(words))
        || document
            .children(node)
            .into_iter()
            .any(|child| says_within(document, child, words))
}
