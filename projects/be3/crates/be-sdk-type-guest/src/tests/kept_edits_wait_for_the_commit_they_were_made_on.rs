use super::*;

/// The commit the edits kept across a stop were made on cannot be read yet, the connection being
/// lost: that says nothing of it, and they are kept, for the replica
/// the host opens once it can.
#[test]
fn kept_edits_wait_for_the_commit_they_were_made_on() {
    let mut sim = Sim::<ProseContent>::new(2, prose_with_undo_module);
    sim.keeps_edits = true;
    sim.publish_elsewhere(&prose_of("one two three four"));
    sim.stalled_from = Some(1);
    sim.open(1);
    sim.attach(1, 1, true);
    sim.erase(1, 1, 4..8);
    sim.settle();
    sim.crash(1);
    sim.held.clear();
    sim.stalled_from = None;
    sim.publish_elsewhere(&prose_of("zero one two three four"));

    sim.load_stalled = true;
    sim.open(1);
    let head = sim.held.pop().expect("it reads the head");
    sim.load_stalled = false;
    sim.act(head.0, head.1);
    sim.load_stalled = true;
    sim.settle();
    let made_on = sim.held.pop().expect("it reads what its edit was made on");
    sim.load_stalled = false;
    sim.not_yet_loads = 1;
    sim.act(made_on.0, made_on.1);
    sim.settle();
    assert_eq!(sim.not_yet_loads, 0, "it could not");
    sim.reopen(1);
    assert_eq!(prose(&sim.content(1)), "zero one three four");
    assert!(sim.errors.is_empty(), "{:?}", sim.errors);
}
