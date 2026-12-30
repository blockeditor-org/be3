use super::*;

use be_block_graph::BlockParent;
use be_type_text::{TextBlock, TextContent};

/// A note holds a counter whose summary does not read: a copy or a block file of the note would
/// lack it without a word, so neither is made.
#[test]
fn a_copy_goes_on_only_with_all_of_its_tree() {
    let harness = Harness::start();
    let organization = Uuid::now_v7();
    let directory = harness.directory.join("local");
    let local = || Config {
        local: true,
        server_url: String::new(),
        organization,
        ..harness.config(directory.clone())
    };
    start(local());
    let (note, counter) = (Uuid::now_v7(), Uuid::now_v7());
    let body = be_block_content::block_url::block_url("", organization, counter);
    create(
        note,
        TextContent::CONTENT_TYPE,
        BlockParent::Root,
        be_block_content::BlockMetadata::named("Note"),
        Some(TextBlock::of(&body).written()),
        false,
    );
    create(
        counter,
        CounterContent::CONTENT_TYPE,
        BlockParent::Block(note),
        be_block_content::BlockMetadata::default(),
        None,
        false,
    );
    copied(note, BlockParent::Root).expect("it is copied while all of it reads");
    quit();

    crate::testing::damage_summary(&directory, counter);

    start(local());
    let refused = copied(note, BlockParent::Root).expect_err("some of it does not read");
    assert_eq!(refused, "Some of it is damaged on this device.");
    let (sender, receiver) = std::sync::mpsc::channel();
    export(note, move |exported| {
        let _ = sender.send(exported.map(|_| ()));
    });
    let refused = receiver.recv().expect("the export answers");
    assert_eq!(
        refused,
        Err("some of it is damaged on this device".to_owned())
    );
}
