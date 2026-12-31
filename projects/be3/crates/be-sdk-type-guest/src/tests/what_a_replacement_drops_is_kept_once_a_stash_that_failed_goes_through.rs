use super::*;

/// The stash of what a replacement dropped fails once: nothing is sealed until it is made again,
/// which history then keeps.
#[test]
fn what_a_replacement_drops_is_kept_once_a_stash_that_failed_goes_through() {
    let mut sim = Sim::<CounterContent>::new(1, counter_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.operate(0, 1, Counter::add(1));
    sim.settle();
    sim.stalled_submits = true;
    let mut replacement = CounterContent::default();
    replacement.apply(&Counter::add(100));
    sim.send_from_editor(0, 1, FromEditor::Replace(replacement.encode()));
    sim.settle();
    sim.operate(0, 1, Counter::add(10));
    sim.settle();
    let head = sim.head;
    (sim.stalled_submits, sim.stash_stalled) = (false, true);
    for (device, call) in std::mem::take(&mut sim.held) {
        sim.act(device, call);
    }
    sim.settle();
    let Some((0, Call::Stash { reply, .. })) = sim.held.pop() else {
        panic!("what was typed is on its way to history");
    };
    sim.stash_stalled = false;
    sim.to(0, |host| {
        reply.send(host, &Err("the disk is full".to_owned()))
    });
    sim.settle();
    assert_eq!(sim.head, head, "nothing is sealed over it");

    sim.advance(60_000);
    assert_eq!(count(&sim.head_content()), 100);
    assert!(sim.kept(|content| count(content) == 11));
}
