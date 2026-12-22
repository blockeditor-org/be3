use super::*;

/// A replica whose opening content is not to be had yet takes what its editors send and submits
/// none of it: the host is told the order lacks it all, so that it keeps it for the replica it
/// opens in this one's place.
#[test]
fn a_replica_whose_opening_is_not_yet_to_be_had_says_the_order_lacks_its_edits() {
    let mut sim = Sim::<CounterContent>::new(1, counter_module);
    let mut content = CounterContent::default();
    content.apply(&Counter::add(1));
    sim.publish_elsewhere(&content);
    sim.not_yet_loads = 1;
    sim.open(0);
    assert_eq!(sim.not_yet_loads, 0, "the opening read the head");

    sim.attach(0, 1, true);
    for by in [5, 20] {
        let operation = CounterContent::encode_operation(&Counter::add(by));
        sim.send_from_editor(
            0,
            1,
            FromEditor::Operate {
                gesture: None,
                operation,
            },
        );
    }
    sim.settle();
    let status = &sim.devices[0].status;
    assert_eq!(status.taken, 2);
    assert_eq!(status.journaled_taken, 0);
    assert!(!status.journaled && !status.clean);

    sim.close(0);
    assert!(sim.devices[0].released, "closing released the replica");
    assert_eq!(sim.devices[0].status.journaled_taken, 0);
}
