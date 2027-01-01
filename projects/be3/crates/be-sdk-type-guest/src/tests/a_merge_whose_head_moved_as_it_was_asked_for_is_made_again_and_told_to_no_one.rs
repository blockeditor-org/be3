use super::*;

/// The head moves again while the host works out a merge with it: that ends by itself, as the merge
/// is asked for again on its timer, so no one is told of an error.
#[test]
fn a_merge_whose_head_moved_as_it_was_asked_for_is_made_again_and_told_to_no_one() {
    let mut sim = Sim::<ChecklistContent>::new(1, checklist_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.operate(0, 1, add("ours"));
    sim.settle();
    let mut theirs = ChecklistContent::default();
    theirs.apply(&add("theirs"));
    sim.moved_resumes = 2;
    sim.publish_elsewhere(&theirs);
    for _ in 0..4 {
        sim.advance(5_000);
    }
    assert_eq!(sim.moved_resumes, 0, "it was asked for again");
    let mut saved = texts(&sim.head_content());
    saved.sort();
    assert_eq!(saved, ["ours", "theirs"]);
    assert!(sim.devices[0].status.clean);
    assert!(sim.errors.is_empty(), "{:?}", sim.errors);
}
