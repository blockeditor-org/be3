use super::*;

/// Another device's edit is numbered after what a replacement replaces was kept, and that device
/// is gone before the replacement lands: the one that made the replacement keeps the edit.
#[test]
fn an_edit_numbered_before_a_replacement_lands_is_kept_though_its_author_is_gone() {
    let mut sim = Sim::<CounterContent>::new(2, counter_module);
    for device in 0..2 {
        sim.open(device);
        sim.attach(device, 1, true);
    }
    sim.operate(0, 1, Counter::add(1));
    sim.settle();
    sim.stalled_from = Some(0);
    let mut replacement = CounterContent::default();
    replacement.apply(&Counter::add(100));
    sim.send_from_editor(0, 1, FromEditor::Replace(replacement.encode()));
    sim.settle();
    assert_eq!(sim.held.len(), 1, "the replacement is on its way");
    sim.operate(1, 1, Counter::add(10));
    sim.settle();
    assert_eq!(count(&sim.content(0)), 11, "the edit was numbered");
    sim.crash(1);

    sim.unstall();
    assert_eq!(count(&sim.head_content()), 100);
    assert!(sim.kept(|content| count(content) == 11));
}
