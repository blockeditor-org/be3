use super::*;

/// Two blocks whose names the server refuses at once are one notice. A third refused later is one
/// of its own, though others are listed already, and more refused of a listed one is none.
#[test]
fn blocks_set_aside_together_are_told_in_one_notice_and_each_once() {
    let harness = Harness::relayed();
    harness.connect();
    let blocks = ["Plan", "Map", "List"].map(|name| {
        let block = Uuid::new_v4();
        create(
            block,
            CounterContent::CONTENT_TYPE,
            be_block_graph::BlockParent::Root,
            be_block_content::BlockMetadata::named(name),
            None,
            false,
        );
        block
    });
    flush_and_send();
    let refuse = |block, letter: &str| set_name(block, Some(letter.repeat(70 * 1024)));
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    refuse(blocks[0], "n");
    refuse(blocks[1], "n");
    flush();
    harness.relay().offline(false);
    retry_now();
    let asides = |count: usize| {
        wait_until("set the names aside", |shared| {
            let aside = shared.unsent.iter().map(|unsent| unsent.commits.len());
            aside.sum::<usize>() == count && !shared.draining && shared.waiting == 0
        });
    };
    asides(2);
    noticed("among the unsent edits");
    assert_eq!(
        notices_about("among the unsent edits"),
        ["2 files were not sent. They wait among the unsent edits."]
    );
    be_host_base::notices::clear();

    refuse(blocks[2], "n");
    asides(3);
    noticed("“List”");
    be_host_base::notices::clear();

    refuse(blocks[0], "m");
    asides(4);
    assert_eq!(notices_about(""), [""; 0], "told of a block listed already");
}
