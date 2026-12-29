use super::*;
use crate::graph::Listing;

/// A block the server has, whose summary this device keeps does not read, nor could be written
/// anew: that no summary here tells of it says nothing of whether it is there, so what the server
/// answers of it is shown.
#[test]
fn a_block_whose_summary_here_is_damaged_is_listed_as_the_server_has_it() {
    let harness = Harness::relayed();
    let personal = harness.connect_personal();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    flush_and_send();
    let peer = || crate::wait_until("has its peer", |held| held.peer.clone());
    let answered = peer().known_summary(block).expect("this device has it");
    quit();
    let directory = harness.directory.join("personal");
    crate::testing::damage_summary(&directory, block);

    harness.relay().offline(true);
    start(Config {
        organization: personal,
        ..harness.config(directory)
    });
    let peer = peer();
    assert!(peer.known_summary(block).is_none());
    let sequence = answered.changed;
    let answer = (Listing::Block(block), vec![answered], sequence);
    let listed = crate::worker::listed_nodes(&peer, vec![answer], peer.sent_since());
    assert_eq!(listed[0].1.len(), 1);
}
