use super::*;

/// A build that cannot read the journal starts it over, and the server refuses the trim, as it
/// does once the head moved: what is typed waits, as the journal would drop it, until the head
/// that moved is heard and the journal starts there. The edit then lands once.
#[test]
fn an_edit_waits_for_a_start_over_the_server_refused_until_it_lands() {
    let mut sim = Sim::<ChecklistContent>::new(2, checklist_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.operate(0, 1, add("saved"));
    sim.advance(crate::QUIET_INTERVAL);
    let saved = sim.head_content();
    sim.operate(0, 1, add("written by the old build"));
    sim.settle();
    sim.crash(0);

    sim.devices[1].tag = SessionTag([9; 32]);
    sim.refuse_trims = true;
    sim.open(1);
    sim.attach(1, 1, true);
    sim.follow_lacking(1, 1);
    sim.operate(1, 1, add("written by the new build"));
    sim.settle();
    assert_ne!(sim.journal_tag, SessionTag([9; 32]), "the trim was refused");
    assert_eq!(sim.lacking(1, 1), 1, "the edit is on its device alone");

    sim.refuse_trims = false;
    let mut elsewhere = saved;
    elsewhere.apply(&add("written elsewhere"));
    sim.publish_elsewhere(&elsewhere);
    sim.advance(crate::QUIET_INTERVAL);
    sim.advance(crate::QUIET_INTERVAL);
    assert_eq!(sim.journal_tag, SessionTag([9; 32]));
    let mut texts = texts(&sim.head_content());
    texts.sort();
    assert_eq!(
        texts,
        ["saved", "written by the new build", "written elsewhere"]
    );
    assert_eq!(sim.lacking(1, 1), 0);
}
