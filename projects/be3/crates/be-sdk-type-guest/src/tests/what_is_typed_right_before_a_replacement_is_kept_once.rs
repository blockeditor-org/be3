use super::*;

/// The order lacks what was typed right before a replacement as that is asked for. What it replaces
/// is kept with that in it, and not again as the replacement lands.
#[test]
fn what_is_typed_right_before_a_replacement_is_kept_once() {
    let mut sim = Sim::<CounterContent>::new(1, counter_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.settle();
    sim.stalled_submits = true;
    sim.operate(0, 1, Counter::add(1));
    let mut replacement = CounterContent::default();
    replacement.apply(&Counter::add(100));
    sim.send_from_editor(0, 1, FromEditor::Replace(replacement.encode()));
    sim.settle();
    sim.unstall();
    assert_eq!(count(&sim.head_content()), 100);
    let stored = sim.commits.values();
    let contents = stored.map(|stored| count(&CounterContent::decode(&stored.bytes).unwrap()));
    assert_eq!(contents.filter(|count| *count == 1).count(), 1);
}
