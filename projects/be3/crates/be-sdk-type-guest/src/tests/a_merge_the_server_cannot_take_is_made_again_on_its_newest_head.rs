use super::*;

/// A merge that fails to publish is made again on its timer, on the head the block has by then:
/// one that moved meanwhile is not forgotten. The edits made before it and numbered after it
/// land, and the holder seals again.
#[test]
fn a_merge_the_server_cannot_take_is_made_again_on_its_newest_head() {
    let mut sim = Sim::<ProseContent>::new(1, prose_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.type_at(0, 1, 0, "one\ntwo\nthree\nfour");
    sim.advance(crate::QUIET_INTERVAL);

    sim.stalled_submits = true;
    sim.type_at(0, 1, 0, "A");
    sim.type_at(0, 1, 2, "B");
    sim.fail_publishes = 2;
    sim.publish_elsewhere(&prose_of("one\ntwo\nTHREE\nfour"));
    sim.settle();
    assert_eq!(sim.failed_publishes, 1, "the merge was published");
    let newest = sim.publish_elsewhere(&prose_of("one\ntwo\nTHREE\nFOUR"));
    sim.unstall();
    sim.settle();
    assert_eq!(sim.head, Some(newest));
    assert!(
        !sim.devices[0].status.clean && !sim.devices[0].status.owes_seal,
        "the merge waits for its timer, owing no seal meanwhile: {:?}",
        sim.devices[0].status
    );

    sim.advance(crate::replica::MERGE_RETRY_CEILING);
    sim.advance(crate::QUIET_INTERVAL);
    assert_eq!(prose(&sim.content(0)), "AoBne\ntwo\nTHREE\nFOUR");
    assert_eq!(sim.errors.len(), 1, "told once: {:?}", sim.errors);
    sim.type_at(0, 1, 0, "C");
    sim.advance(crate::QUIET_INTERVAL);
    assert_eq!(
        prose(&sim.head_content()),
        "CAoBne\ntwo\nTHREE\nFOUR",
        "the holder seals again"
    );
}
