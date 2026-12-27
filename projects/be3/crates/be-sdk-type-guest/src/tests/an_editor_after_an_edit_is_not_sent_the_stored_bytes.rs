use super::*;

/// An edit that lands before any editor is there, and one the journal holds when the replica opens.
#[test]
fn an_editor_after_an_edit_is_not_sent_the_stored_bytes() {
    let mut sim = Sim::<ChecklistContent>::new(2, checklist_module);
    let mut stored = ChecklistContent::default();
    stored.apply(&add("stored"));
    sim.head = Some(sim.write(stored.encode(), Vec::new()));
    sim.open(0);
    sim.open(1);
    sim.attach(0, 1, true);
    sim.operate(0, 1, add("edited"));
    sim.settle();
    sim.attach(1, 1, true);
    assert_eq!(texts(sim.mirror(1, 1)), ["stored", "edited"]);

    sim.crash(1);
    sim.open(1);
    sim.attach(1, 2, true);
    assert_eq!(texts(sim.mirror(1, 2)), ["stored", "edited"]);
}
