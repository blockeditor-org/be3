use super::*;

/// The content is replaced, and typed in, and the holder is gone before it seals. A replica that
/// opens on the journal holds what those that heard it do, and keeps the replacement in history
/// as it seals.
#[test]
fn a_replacement_in_the_journal_replaces_what_a_replica_opens_on() {
    let mut sim = Sim::<ChecklistContent>::new(3, checklist_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.operate(0, 1, add("sealed"));
    sim.advance(crate::QUIET_INTERVAL);
    assert_eq!(texts(&sim.head_content()), ["sealed"]);

    sim.stalled = true;
    sim.operate(0, 1, add("before"));
    let mut replacement = ChecklistContent::default();
    replacement.apply(&add("replacement"));
    sim.send_from_editor(0, 1, FromEditor::Replace(replacement.encode()));
    sim.settle();
    sim.operate(0, 1, add("after"));
    sim.settle();
    sim.open(1);
    sim.settle();
    assert_eq!(texts(&sim.content(1)), ["replacement", "after"]);
    assert_eq!(texts(&sim.head_content()), ["sealed"], "nothing is sealed");

    // The other takes the lease and seals at once, as a seal is due.
    sim.stalled = false;
    sim.crash(0);
    sim.held.clear();
    sim.advance(crate::QUIET_INTERVAL);
    sim.advance(crate::QUIET_INTERVAL);
    assert_eq!(texts(&sim.head_content()), ["replacement", "after"]);
    assert!(sim.kept(|content| texts(content) == ["sealed", "before"]));
    assert!(sim.errors.is_empty(), "{:?}", sim.errors);
}
