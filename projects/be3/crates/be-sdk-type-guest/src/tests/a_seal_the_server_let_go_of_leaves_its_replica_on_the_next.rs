use super::*;

/// The holder takes a head made elsewhere, and the server lets go of that as another replaces it,
/// before a peer could read it: once the peer hears of the next it holds what the others do, what
/// was typed since too, and closes. Until it is opened again there it shows nothing past the head
/// it lacks.
#[test]
fn a_seal_the_server_let_go_of_leaves_its_replica_on_the_next() {
    let mut sim = Sim::<CounterContent>::new(2, counter_module);
    for device in 0..2 {
        sim.open(device);
        sim.attach(device, 1, true);
    }
    sim.operate(0, 1, Counter::add(1));
    sim.advance(crate::QUIET_INTERVAL);
    let elsewhere = |sim: &mut Sim<CounterContent>, by: i64| {
        let mut content = sim.head_content();
        content.apply(&Counter::add(by));
        sim.late_seals = Some(Vec::new());
        sim.publish_elsewhere(&content)
    };

    let first = elsewhere(&mut sim, 10);
    sim.not_yet_commit = Some(first);
    sim.tell_late_seals();
    assert_eq!(sim.errors.len(), 1, "{:?}", sim.errors);
    // Numbered on that head, both wait for it.
    sim.operate(0, 1, Counter::add(100));
    sim.operate(1, 1, Counter::add(1_000));
    sim.stalled_rejoins = true;
    sim.advance(crate::QUIET_INTERVAL);
    assert_eq!(sim.rejoins, [1], "the holder's seal replaced that head");
    assert_eq!(
        count(sim.mirror(1, 1)),
        1_001,
        "it shows the entry before it"
    );
    sim.stalled_rejoins = false;
    sim.settle();

    elsewhere(&mut sim, 10_000);
    sim.tell_late_seals();
    for _ in 0..4 {
        sim.advance(30_000);
    }
    for device in 0..2 {
        assert_eq!(count(sim.mirror(device, 1)), 11_111, "device {device}");
    }
    assert_eq!(count(&sim.head_content()), 11_111);
    assert_eq!(sim.errors.len(), 2, "{:?}", sim.errors);
    sim.close(1);
    assert!(sim.devices[1].replica.is_none(), "it closes");
}
