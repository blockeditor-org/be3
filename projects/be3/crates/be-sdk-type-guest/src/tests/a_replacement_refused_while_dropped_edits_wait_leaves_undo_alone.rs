use super::*;

/// A replacement asked for while the stash of what another dropped here is on its way is refused:
/// the content stays, and so does what was typed since and its undo.
#[test]
fn a_replacement_refused_while_dropped_edits_wait_leaves_undo_alone() {
    let mut sim = Sim::<CounterContent>::new(2, counter_module);
    for device in 0..2 {
        sim.open(device);
        sim.attach(device, 1, true);
    }
    sim.stalled_from = Some(1);
    sim.operate(1, 1, Counter::add(1));
    sim.settle();
    let mut replacement = CounterContent::default();
    replacement.apply(&Counter::add(100));
    sim.replace(0, &replacement);
    sim.settle();
    sim.operate(1, 1, Counter::add(10));
    sim.settle();

    let change = Change::Replace {
        bytes: CounterContent::default().encode(),
        restores: true,
    };
    assert!(!sim.change(1, change));
    assert_eq!(count(&sim.content(1)), 110);
    assert!(sim.change(1, Change::Undo));
    assert_eq!(count(&sim.content(1)), 100);
}
