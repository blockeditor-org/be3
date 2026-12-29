use be_block_content::BlockContent;
use be_type_text::{TextBlock, TextContent};

use super::*;

/// The stack stops as a text takes a new copy in a block's place: the copy is made all the same, so
/// the text names no block that is nowhere.
#[test]
fn a_copy_put_in_place_as_the_stack_stops_is_made() {
    let harness = Harness::start();
    let organization = Uuid::now_v7();
    let local = || Config {
        local: true,
        server_url: String::new(),
        organization,
        ..harness.config(harness.directory.join("local"))
    };
    start(local());
    wait_until("knew text", |_| is_known(TextContent::CONTENT_TYPE));
    let (notes, source, copy) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::now_v7());
    let link = be_block_content::block_url::block_url("", Uuid::nil(), source);
    for (block, name, body) in [
        (source, "Source", "source"),
        (notes, "Notes", link.as_str()),
    ] {
        create(
            block,
            TextContent::CONTENT_TYPE,
            be_block_graph::BlockParent::Root,
            be_block_content::BlockMetadata::named(name),
            Some(TextBlock::of(body).written()),
            false,
        );
    }
    ask_for(vec![Query::Roots]);
    wait_until("listed the roots", |shared| {
        shared.graph.get(source).is_some()
    });
    ask_for(vec![Query::Block(copy)]);
    replace_with_copy(notes, TextContent::CONTENT_TYPE, source, copy)
        .expect("the text and the source are known");
    stop_now();
    platform::wait_for_stopped();

    start(local());
    for block in [notes, copy] {
        open(block, TextContent::CONTENT_TYPE);
    }
    let text = |shared: &Shared, block: Uuid| {
        let held = shared.blocks.get(&block)?;
        Some(TextBlock::text(&TextContent::decode(held.bytes()).ok()?))
    };
    wait_until("names the copy, which is there", |shared| {
        text(shared, notes).is_some_and(|text| text.contains(&copy.to_string()))
            && text(shared, copy).as_deref() == Some("source")
    });
}
