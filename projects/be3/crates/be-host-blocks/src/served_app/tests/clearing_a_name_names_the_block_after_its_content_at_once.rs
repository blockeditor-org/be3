use super::*;

use be_block_content::LiveEdit;
use be_type_text::{TextBlock, TextContent};

/// A named block whose name is cleared is named after its content at once, without another edit.
#[test]
fn clearing_a_name_names_the_block_after_its_content_at_once() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let block = made(TextContent::CONTENT_TYPE);
    let mut editor = Editor::open(block, TextContent::CONTENT_TYPE);
    editor.to_replica(block, TextContent::CONTENT_TYPE, &FromEditor::Resend);
    be_host_stack::wait_until("held and listed the text", |shared| {
        (shared.blocks.contains_key(&block) && shared.graph.get(block).is_some()).then_some(())
    });
    let name = || be_host_stack::node(block).and_then(|node| node.metadata.name());

    be_host_stack::set_name(block, Some("Research".to_owned()));
    let shown = be_host_stack::content(block)
        .and_then(|content| TextContent::decode(content.bytes()).ok())
        .expect("the new stack holds the text");
    let edit = TextBlock::rewrite(&shown, 1, b"Example Domain").expect("the text changes");
    be_host_stack::operate(block, TextContent::encode_operation(&edit));
    be_host_stack::wait_until("wrote \"Example Domain\"", |shared| {
        let held = shared.blocks.get(&block)?;
        let text = TextContent::decode(held.bytes()).ok()?;
        (TextBlock::text(&text) == "Example Domain").then_some(())
    });
    assert_eq!(name().as_deref(), Some("Research"));

    be_host_stack::set_name(block, None);
    assert_eq!(name().as_deref(), Some("Example Domain"));
}
