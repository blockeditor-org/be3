use super::*;

/// What is typed after a replacement was asked for shows while the server has yet to keep what it
/// replaces, and while it has yet to number it. The replacement drops it, and history keeps it.
#[test]
fn what_is_typed_while_a_replacement_is_on_its_way_is_kept() {
    for (stash, submits) in [(true, false), (false, true)] {
        let mut sim = Sim::<CounterContent>::new(1, counter_module);
        sim.open(0);
        sim.attach(0, 1, true);
        sim.operate(0, 1, Counter::add(1));
        sim.settle();
        (sim.stash_stalled, sim.stalled_submits) = (stash, submits);
        let mut replacement = CounterContent::default();
        replacement.apply(&Counter::add(100));
        sim.send_from_editor(0, 1, FromEditor::Replace(replacement.encode()));
        sim.settle();
        assert_eq!(sim.held.len(), 1, "the replacement is on its way");
        sim.operate(0, 1, Counter::add(10));
        sim.settle();
        assert_eq!(count(&sim.content(0)), 11, "what is typed shows");

        sim.unstall();
        assert_eq!(count(&sim.content(0)), 100);
        assert_eq!(count(&sim.head_content()), 100);
        assert!(sim.kept(|content| count(content) == 1));
        assert!(sim.kept(|content| count(content) == 11));
    }
}
