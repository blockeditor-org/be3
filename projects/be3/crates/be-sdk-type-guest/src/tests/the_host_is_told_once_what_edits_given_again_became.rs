use super::*;

/// A device types letter by letter before its join is answered. Opened again on the journal, whose
/// positions are others, its replica tells the host once what they all became.
#[test]
fn the_host_is_told_once_what_edits_given_again_became() {
    let mut sim = Sim::<ProseContent>::new(2, prose_with_undo_module);
    sim.keeps_edits = true;
    sim.publish_elsewhere(&prose_of("one two"));
    sim.open(0);
    sim.attach(0, 1, true);
    sim.type_at(0, 1, 0, "zero ");
    sim.settle();
    sim.advance(crate::QUIET_INTERVAL);

    let journal = sim.journal.take();
    sim.stalled_from = Some(1);
    sim.open(1);
    sim.attach(1, 1, true);
    for at in 0..30 {
        sim.type_at(1, 1, "zero one two".len() + at, "a");
    }
    sim.settle();
    sim.held.clear();
    sim.stalled_from = None;
    sim.journal = journal;
    sim.withholds = true;
    let before = sim.devices[1].told_carried;
    sim.reopen(1);
    assert_eq!(sim.devices[1].told_carried, before + 1);
    let typed = format!("zero one two{}", "a".repeat(30));
    assert_eq!(prose(&sim.content(1)), typed);
}
