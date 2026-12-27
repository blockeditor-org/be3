use super::*;

/// A device deletes a word on a commit, and stops before the server has that. Another opens the
/// block on the same commit, alone and with no editor, and takes a newer head, which its positions
/// then name: an edit made there and sealed does not make them those of the commit it opened on.
/// The first device opens again on what that sealed, and its edit deletes the word it did.
#[test]
fn an_edit_kept_from_before_a_head_was_taken_lands_where_it_was_made() {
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

    sim.open(0);
    sim.publish_elsewhere(&prose_of("zero one two three four"));
    sim.attach(0, 1, true);
    assert_eq!(sim.typed(0, 1), "zero one two three four");
    sim.type_at(0, 1, 23, "!");
    sim.settle();
    sim.advance(crate::QUIET_INTERVAL);
    assert_eq!(prose(&sim.head_content()), "zero one two three four!");

    sim.open(1);
    sim.settle();
    for device in 0..2 {
        assert_eq!(prose(&sim.content(device)), "zero one three four!");
    }
    assert!(sim.errors.is_empty(), "{:?}", sim.errors);
}
