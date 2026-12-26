use super::*;

/// A build that cannot read the journal starts it over, and the trim never takes (it was lost on
/// the way, or the device could not list what it names). No head moves and no lease changes hands:
/// it is sent again on its timer, and the edit typed meanwhile lands.
#[test]
fn a_start_over_the_server_never_took_is_sent_again_with_nothing_else_moving() {
    let mut sim = Sim::<ChecklistContent>::new(2, checklist_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.operate(0, 1, add("saved"));
    sim.advance(crate::QUIET_INTERVAL);
    sim.operate(0, 1, add("written by the old build"));
    sim.settle();
    sim.crash(0);

    sim.devices[1].tag = SessionTag([9; 32]);
    sim.refuse_trims = true;
    sim.open(1);
    sim.attach(1, 1, true);
    sim.follow_lacking(1, 1);
    sim.operate(1, 1, add("written by the new build"));
    sim.advance(crate::replica::RETRY_CEILING);
    assert_eq!(sim.lacking(1, 1), 1, "the edit is on its device alone");

    sim.refuse_trims = false;
    sim.advance(crate::replica::RETRY_CEILING);
    assert_eq!(
        sim.journal_tag,
        SessionTag([9; 32]),
        "the journal starts over"
    );
    assert_eq!(sim.lacking(1, 1), 0, "the server holds the edit");
    sim.advance(crate::QUIET_INTERVAL);
    assert_eq!(
        texts(&sim.head_content()),
        ["saved", "written by the new build"]
    );
}
