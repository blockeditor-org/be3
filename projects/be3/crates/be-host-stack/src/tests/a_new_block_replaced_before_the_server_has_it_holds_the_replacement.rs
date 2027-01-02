use super::*;
use be_type_text::{TextBlock, TextContent};

/// Online, a text is made, typed in, sealed and replaced while its creation waits to be sent. What it held
/// is stashed on this device until the server has the block, rather than asked of a server that
/// does not know it, which had the replacement dropped.
#[test]
fn a_new_block_replaced_before_the_server_has_it_holds_the_replacement() {
    let harness = Harness::start();
    harness.connect();
    crate::hold_drains(true);
    let text = Uuid::new_v4();
    create(
        text,
        TextContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::named("Note"),
        Some(TextBlock::of("").written()),
        false,
    );
    open(text, TextContent::CONTENT_TYPE);
    type_text(text, 0, "apples");
    flush();
    let replacement = TextBlock::of("cherries only").written();
    replace(text, TextContent::CONTENT_TYPE, replacement);
    wait_until("showed the replacement", |shared| {
        text_of(shared, text).as_deref() == Some("cherries only")
    });

    crate::hold_drains(false);
    flush_and_send();
    let elsewhere = text_elsewhere(&harness, text);
    assert_eq!(elsewhere.as_deref(), Some("cherries only"));
}
