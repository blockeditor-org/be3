use super::*;

/// A merge the server could not be given is made again on a timer that doubles, reported once,
/// and no seal goes on the head it left meanwhile.
#[test]
fn a_merge_that_could_not_be_sent_is_tried_again_on_a_timer() {
    let mut sim = Sim::<ChecklistContent>::new(1, checklist_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.operate(0, 1, add("ours"));
    sim.settle();
    let mut theirs = ChecklistContent::default();
    theirs.apply(&add("theirs"));
    sim.fail_publishes = 3;
    sim.publish_elsewhere(&theirs);
    let mut failed = vec![sim.failed_publishes];
    for _ in 0..4 {
        sim.advance(5_000);
        failed.push(sim.failed_publishes);
    }
    assert_eq!(failed, [1, 2, 2, 3, 3], "the wait did not double");
    assert_eq!(sim.errors.len(), 1, "{:?}", sim.errors);
    for _ in 0..4 {
        sim.advance(5_000);
    }
    assert_eq!(sim.rejections, 0, "a seal was made on the head it left");
    let mut saved = texts(&sim.head_content());
    saved.sort();
    assert_eq!(saved, ["ours", "theirs"]);
    assert!(sim.devices[0].status.clean);
}
