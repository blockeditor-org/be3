use super::*;

/// The server will never take a merge it refused for what it holds, so the holder neither seals
/// nor merges until the order holds more, though it hears of the head again,
/// and says so once. An edit that makes the content one
/// the server takes saves both sides.
#[test]
fn a_merge_the_server_refuses_for_good_waits_for_the_next_edit() {
    let mut sim = Sim::<ChecklistContent>::new(1, checklist_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.operate(0, 1, add("ours"));
    sim.settle();
    let mut theirs = ChecklistContent::default();
    theirs.apply(&add("theirs"));
    sim.refuse_publishes = true;
    let head = sim.publish_elsewhere(&theirs);
    assert_eq!(sim.failed_publishes, 1, "the merge was made and refused");
    sim.moved(head, None);
    for _ in 0..600 {
        sim.advance(1_000);
    }
    assert_eq!(sim.failed_publishes, 1, "it was made again");
    assert_eq!(sim.rejections, 0, "a seal was made on the head it left");
    assert_eq!(sim.errors.len(), 1, "{:?}", sim.errors);
    assert!(!sim.devices[0].status.owes_seal);

    sim.refuse_publishes = false;
    sim.operate(0, 1, add("more"));
    sim.settle();
    sim.advance(2 * crate::QUIET_INTERVAL);
    let mut saved = texts(&sim.head_content());
    saved.sort();
    assert_eq!(saved, ["more", "ours", "theirs"]);
    assert!(sim.devices[0].status.clean);
}
