use super::*;

/// The disk takes no stash of an edit another device's replacement dropped unsent, more is typed,
/// and the device stops. Given again what the order lacks, the replica opened next makes both.
#[test]
fn an_edit_a_replacement_dropped_unsent_outlives_a_crash_though_more_was_typed() {
    let mut sim = Sim::<CounterContent>::new(2, counter_module);
    for device in 0..2 {
        sim.open(device);
        sim.attach(device, 1, true);
    }
    sim.keeps_edits = true;
    sim.stalled_submits = true;
    sim.operate(1, 1, Counter::add(1));
    let mut replacement = CounterContent::default();
    replacement.apply(&Counter::add(100));
    sim.send_from_editor(0, 1, FromEditor::Replace(replacement.encode()));
    sim.settle();
    let (_, reload) = sim.held.pop().expect("the replacement is on its way");
    sim.held.clear();
    (sim.stalled_submits, sim.stash_stalled) = (false, true);
    sim.act(0, reload);
    sim.settle();
    let Some((1, Call::Stash { reply, .. })) = sim.held.pop() else {
        panic!("the edit is on its way to history");
    };
    sim.to(1, |host| reply.send(host, &Err("the disk is full".into())));
    sim.settle();
    sim.operate(1, 1, Counter::add(10));
    sim.settle();
    sim.crash(1);
    sim.unstall();

    sim.open(1);
    sim.settle();
    assert_eq!(count(&sim.content(0)), 111);
}
