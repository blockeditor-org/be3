use super::*;

use be_block_content::{BlockContent, LiveEdit};
use be_type_text::{TextBlock, TextContent};

/// Rewrites the whole text `block` holds to `text` as `client`, made on what the stack reads of
/// it (`content`), then waits until the stack holds it.
fn rewritten(block: Uuid, client: u64, text: &str) {
    let held = content(block)
        .and_then(|content| TextContent::decode(content.bytes()).ok())
        .expect("the stack holds the text");
    let edit = TextBlock::rewrite(&held, client, text.as_bytes()).expect("the text changes");
    operate(block, TextContent::encode_operation(&edit));
    wait_until(&format!("held {text:?}"), |shared| {
        shared
            .blocks
            .get(&block)
            .and_then(|held| TextContent::decode(held.bytes()).ok())
            .is_some_and(|shown| TextBlock::text(&shown) == text)
    });
}

/// What the stack reads of a text is its stored form, whose items come back with ids of their
/// own: a rewrite made on it after another client's rewrite names items only the live replica
/// has, and lands all the same, carried over as made on what the host read.
#[test]
fn a_text_rewritten_by_two_clients_in_turn_holds_the_second() {
    let harness = Harness::start();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, TextContent::CONTENT_TYPE);
    open(block, TextContent::CONTENT_TYPE);
    wait_until("held the text", |shared| shared.blocks.contains_key(&block));
    rewritten(block, 1, "Example Domain");
    rewritten(block, 2, "Another Page");
}
