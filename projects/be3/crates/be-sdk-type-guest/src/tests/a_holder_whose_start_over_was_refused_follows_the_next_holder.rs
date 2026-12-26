use super::*;

/// The holder gave up on a part the journal names and starts the order over, which the server
/// refuses, as it does once the head moved. The lease goes to a device that read the journal and
/// seals it: the first counts another order by then, so it opens again on the journal, holds
/// what the seal does, and what was typed in it lands beside what the others typed.
#[test]
fn a_holder_whose_start_over_was_refused_follows_the_next_holder() {
    let mut sim = Sim::<ProseContent>::new(3, prose_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.type_at(0, 1, 0, "start\n");
    sim.advance(crate::QUIET_INTERVAL);
    crate::replica::LARGEST_INLINE.with(|largest| largest.set(64));
    let large = "x".repeat(100);
    sim.type_at(0, 1, 0, &large);
    sim.settle();
    crate::replica::LARGEST_INLINE.with(|largest| largest.set(1 << 20));
    sim.crash(0);

    sim.refuse_trims = true;
    sim.fail_reads = usize::MAX;
    sim.open(1);
    sim.attach(1, 1, true);
    for _ in 0..20 {
        sim.advance(60_000);
    }
    assert!(sim.devices[1].status.holder);
    assert_eq!(prose(&sim.content(1)), "start\n", "it gave the part up");

    sim.fail_reads = 0;
    sim.open(2);
    sim.attach(2, 1, true);
    sim.claim(2);
    sim.settle();
    sim.refuse_trims = false;
    sim.type_at(2, 1, 0, "claimed ");
    for _ in 0..3 {
        sim.advance(crate::QUIET_INTERVAL);
    }
    sim.type_at(1, 1, 0, "typed ");
    for _ in 0..3 {
        sim.advance(crate::QUIET_INTERVAL);
    }
    for device in 1..3 {
        assert_eq!(
            prose(&sim.content(device)),
            format!("typed claimed {large}start\n"),
            "device {device}"
        );
    }
    assert_eq!(
        prose(&sim.head_content()),
        format!("typed claimed {large}start\n")
    );
}
