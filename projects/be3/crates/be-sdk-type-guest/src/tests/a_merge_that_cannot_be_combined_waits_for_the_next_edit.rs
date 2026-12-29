use super::*;

/// The host cannot tell which edits both sides of a merge count, and asked again it would answer
/// the same: the holder says so in its status, and neither seals nor asks on a timer. The next edit
/// has it ask again.
#[test]
fn a_merge_that_cannot_be_combined_waits_for_the_next_edit() {
    let mut sim = Sim::<ChecklistContent>::new(1, checklist_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.operate(0, 1, add("ours"));
    sim.settle();
    let mut theirs = ChecklistContent::default();
    theirs.apply(&add("theirs"));
    sim.uncombined = true;
    sim.publish_elsewhere(&theirs);
    let asked = sim.resumes;
    assert!(asked > 0, "the head was compared");
    for _ in 0..600 {
        sim.advance(1_000);
    }
    assert_eq!(sim.resumes, asked, "it asked again");
    assert!(sim.devices[0].status.uncombined, "it says so");
    assert!(!sim.devices[0].status.owes_seal);

    sim.uncombined = false;
    sim.operate(0, 1, add("more"));
    sim.settle();
    sim.advance(2 * crate::QUIET_INTERVAL);
    let mut saved = texts(&sim.head_content());
    saved.sort();
    assert_eq!(saved, ["more", "ours", "theirs"]);
    assert!(sim.devices[0].status.clean);
    assert!(!sim.devices[0].status.uncombined);
}
