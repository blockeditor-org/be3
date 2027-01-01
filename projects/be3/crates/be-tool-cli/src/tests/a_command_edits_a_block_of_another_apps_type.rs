use be_type_example_counter::CounterContent;

use super::*;

/// The counter's commands run a text block's on one: a command has every block its account may
/// edit, whatever the type.
#[tokio::test]
async fn a_command_edits_a_block_of_another_apps_type() {
    let harness = Harness::start().await;
    let owner = Tracker::new(harness.owner().await, sources());
    let (block, settings) =
        shared_with_an_agent(&harness, &owner, CounterContent::CONTENT_TYPE).await;
    let page = Uuid::now_v7();
    let peer = owner.peer();
    peer.create_block(
        page,
        be_type_text::TextContent::CONTENT_TYPE,
        BlockParent::Block(block),
        &BlockMetadata::named("Notes"),
        false,
    )
    .await
    .unwrap();
    let be = deployed::Deployed::start(&harness, &settings).await;
    let block = block.to_string();
    let page = page.to_string();

    let on_page = |arguments: &[&'static str]| {
        let mut all = vec![block.clone(), "text".to_owned(), page.clone()];
        all.extend(arguments.iter().map(|argument| (*argument).to_owned()));
        all
    };
    for (arguments, typed) in [
        (on_page(&["write", "one"]), ""),
        (on_page(&["append", "-"]), "two"),
    ] {
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        assert_eq!(be.run(&arguments, typed).await.printed(), "");
    }
    assert_eq!(be.run(&[&page, "cat"], "").await.printed(), "one\ntwo\n");
    assert_eq!(be.run(&[&page], "").await.printed(), "one\ntwo\n");
    harness.stop().await;
}
