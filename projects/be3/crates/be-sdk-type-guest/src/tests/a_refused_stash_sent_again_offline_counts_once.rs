use super::*;

/// A replacement drops an edit adding 5 while it is on its way, and the server refuses the stash
/// that keeps it. The device then goes offline, holding the lease, and submits the stash again in
/// its own order: history keeps what was dropped, and the content counts none of it.
#[test]
fn a_refused_stash_sent_again_offline_counts_once() {
    let mut sim = Sim::<CounterContent>::new(2, counter_module);
    for device in 0..2 {
        sim.open(device);
        sim.attach(device, 1, true);
    }
    sim.operate(0, 1, Counter::add(1));
    sim.advance(crate::QUIET_INTERVAL);
    sim.stalled_from = Some(1);
    sim.operate(1, 1, Counter::add(5));
    sim.settle();
    let dropped = std::mem::take(&mut sim.held);
    let mut replacement = CounterContent::default();
    replacement.apply(&Counter::add(100));
    sim.send_from_editor(0, 1, FromEditor::Replace(replacement.encode()));
    sim.settle();
    let [(1, Call::Submit { reply, .. })] = <[_; 1]>::try_from(std::mem::take(&mut sim.held))
        .unwrap_or_else(|held| panic!("one stash is sent, not {}", held.len()))
    else {
        panic!("the stash is a submission");
    };
    sim.stalled_from = None;
    sim.close(0);
    sim.settle();
    sim.offline_submits = true;
    let refused = be_sdk_type_api::host::Submitted::NotTaken("the store failed".into());
    sim.to(1, |host| reply.send(host, &refused));
    sim.settle();
    sim.operate(1, 1, Counter::add(20));
    for _ in 0..3 {
        sim.advance(crate::QUIET_INTERVAL);
    }
    assert_eq!(count(&sim.content(1)), 120);
    assert_eq!(count(&sim.head_content()), 120);
    assert!(
        sim.kept(|content| count(content) == 6),
        "1 and the dropped 5"
    );
    drop(dropped);
}
