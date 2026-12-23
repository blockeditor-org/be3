use super::*;

/// A seal rejected for a newer head is made again behind the merge its rejection asks for. With
/// that merge refused, it would only be rejected again.
#[test]
fn a_seal_waiting_behind_a_refused_merge_is_not_made() {
    let mut sim = Sim::<ChecklistContent>::new(1, checklist_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.operate(0, 1, add("ours"));
    sim.settle();
    let mut theirs = ChecklistContent::default();
    theirs.apply(&add("theirs"));
    sim.quiet = true;
    sim.publish_elsewhere(&theirs);
    sim.quiet = false;
    sim.refuse_publishes = true;
    sim.advance(crate::QUIET_INTERVAL);
    assert_eq!((sim.rejections, sim.failed_publishes), (1, 1));
}
