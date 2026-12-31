use super::*;

/// A replica gives up on a part the journal names, which the holder read: it opens on the commit
/// without the journal's edits, and is in no order it could follow. Once the holder seals, it
/// opens again on the journal that starts from the seal, holds what the others do, and what was
/// typed in it lands.
#[test]
fn a_replica_that_gave_up_on_the_journal_opens_again_once_the_holder_seals() {
    let mut sim = Sim::<ProseContent>::new(2, prose_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.type_at(0, 1, 0, "start\n");
    sim.advance(crate::QUIET_INTERVAL);
    crate::replica::LARGEST_INLINE.with(|largest| largest.set(64));
    let large = "x".repeat(100);
    sim.type_at(0, 1, 0, &large);
    sim.settle();
    crate::replica::LARGEST_INLINE.with(|largest| largest.set(1 << 20));
    // The holder's seals wait, so none lands before the replica gave the part up.
    sim.stalled = true;
    sim.fail_reads = usize::MAX;
    sim.open(1);
    sim.attach(1, 1, true);
    for _ in 0..20 {
        sim.advance(60_000);
    }
    assert_eq!(prose(&sim.content(1)), "start\n", "it gave the part up");
    assert!(sim.devices[1].undo.lost_edits.is_some());

    // What is typed meanwhile waits, and the host gives it again as the replica opens again.
    sim.type_at(1, 1, 0, "typed ");
    let typed = sim.sent_from(1, 1).pop().expect("the editor sent it");
    sim.given_again = vec![(1, typed)];
    sim.unstall();
    for _ in 0..3 {
        sim.advance(crate::QUIET_INTERVAL);
    }
    for device in 0..2 {
        assert_eq!(
            prose(&sim.content(device)),
            format!("typed {large}start\n"),
            "device {device}"
        );
    }
    assert_eq!(prose(&sim.head_content()), format!("typed {large}start\n"));
}
