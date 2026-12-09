use super::*;

use be_block_content::{BlockContent, LiveEdit};
use be_type_text::{TextBlock, TextContent};

/// Writes `line` above the text `block` holds, as `client`: its first line and so its name.
fn written(block: Uuid, client: u64, line: &str) {
    let shown = be_host_stack::content(block)
        .and_then(|content| TextContent::decode(content.bytes()).ok())
        .expect("the new stack holds the text");
    let edit = TextBlock::insert(&shown, client, 0, format!("{line}\n").as_bytes())
        .expect("the text takes the line");
    be_host_stack::operate(block, TextContent::encode_operation(&edit));
    be_host_stack::wait_until(&format!("wrote {line:?}"), |shared| {
        let held = shared.blocks.get(&block)?;
        let text = TextContent::decode(held.bytes()).ok()?;
        TextBlock::text(&text)
            .starts_with(&format!("{line}\n"))
            .then_some(())
    });
}

fn named(block: Uuid, name: &str) {
    be_host_stack::wait_until(&format!("named the block {name:?}"), |shared| {
        let node = shared.graph.get(block)?;
        (node.metadata.name().as_deref() == Some(name)).then_some(())
    });
}

#[test]
fn a_block_is_named_after_its_content_until_someone_names_it() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let block = Uuid::new_v4();
    let mut instances = placed_on(block, TextContent::CONTENT_TYPE);
    instances.next_screens(PASS);
    to_replica(
        &mut instances,
        block,
        &be_sdk_type_guest::editor::FromEditor::Resend,
    );
    be_host_stack::wait_until("held and listed the text", |shared| {
        (shared.blocks.contains_key(&block) && shared.graph.get(block).is_some()).then_some(())
    });

    written(block, 1, "Example Domain");
    instances.next_screens(PASS);
    named(block, "Example Domain");

    be_host_stack::set_name(block, Some("Research".to_owned()));
    written(block, 2, "Another Page");
    instances.next_screens(PASS);
    named(block, "Research");
}
