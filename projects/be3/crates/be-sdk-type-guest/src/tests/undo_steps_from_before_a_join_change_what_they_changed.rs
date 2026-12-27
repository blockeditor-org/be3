use super::*;

/// A device deletes a word on the commit it has while its join is out, and may undo that and
/// redo it, none of it numbered yet. The join answers the order's journal, whose session state
/// counts the same text otherwise: what it did is given again, and undo and redo go on with the
/// word it deleted.
#[test]
fn undo_steps_from_before_a_join_change_what_they_changed() {
    for before in [0, 1, 2] {
        let case = format!("{before} steps before the join");
        let mut sim = Sim::<ProseContent>::new(2, prose_with_undo_module);
        sim.publish_elsewhere(&prose_of("one two three four"));
        sim.open(0);
        sim.attach(0, 1, true);
        sim.type_at(0, 1, 0, "zero ");
        sim.settle();
        sim.break_step(0, 1);
        sim.erase(0, 1, 5..9);
        sim.settle();
        sim.advance(crate::QUIET_INTERVAL);
        assert_eq!(prose(&sim.head_content()), "zero two three four");

        let journal = sim.journal.take();
        sim.keeps_edits = true;
        sim.stalled_from = Some(1);
        sim.open(1);
        sim.attach(1, 1, true);
        sim.erase(1, 1, 5..9);
        sim.settle();
        let (deleted, whole) = ("zero three four", "zero two three four");
        let steps = [(Change::Undo, whole), (Change::Redo, deleted)];
        for (change, shows) in steps.iter().cycle().take(before) {
            assert!(sim.change(1, change.clone()), "{case}");
            assert_eq!(sim.typed(1, 1), *shows, "{case}");
        }
        sim.held.clear();
        sim.stalled_from = None;
        sim.journal = journal;
        let again = steps.iter().take(before);
        sim.steps_again = again.map(|(change, _)| change.clone()).collect();
        sim.reopen(1);
        let shown = [deleted, whole, deleted][before];
        assert_eq!(prose(&sim.content(1)), shown, "{case}");
        assert_eq!(prose(&sim.content(0)), shown, "{case}");

        for (change, shows) in steps.iter().cycle().skip(before).take(2) {
            assert!(sim.change(1, change.clone()), "{case}: there is a step");
            sim.settle();
            assert_eq!(prose(&sim.content(1)), *shows, "{case}");
            assert_eq!(prose(&sim.content(0)), *shows, "{case}");
        }
    }
}
