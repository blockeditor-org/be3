use super::*;

/// The holder's restart is on its way as a head written elsewhere moves the block's. The holder
/// merges it once the restart lands; another that takes the lease meanwhile merges it before,
/// which leaves the restart superseded. Every replica, one that opens on the journal included,
/// counts the same run of the order, and each edit once.
#[test]
fn a_restart_in_flight_as_a_head_moves_leaves_every_replica_in_the_same_run() {
    for claimed in [false, true] {
        let mut sim = Sim::<ProseContent>::new(3, prose_module);
        for device in 0..2 {
            sim.open(device);
            sim.attach(device, 1, true);
        }
        sim.type_at(0, 1, 0, "start\nend");
        sim.advance(crate::QUIET_INTERVAL);
        for round in 0..20 {
            sim.type_at(0, 1, 0, &format!("scratch {round} "));
            let typed = sim.typed(0, 1).find("start").expect("the text is there");
            sim.erase(0, 1, 0..typed);
        }
        sim.type_at(0, 1, 0, "x ");
        sim.settle();
        crate::replica::RESTART_LIMIT.with(|limit| limit.set(8));
        sim.stalled_submits = true;
        sim.advance(crate::QUIET_INTERVAL);
        assert_eq!(sim.held.len(), 1, "the restart is on its way");
        crate::replica::RESTART_LIMIT.with(|limit| limit.set(usize::MAX));

        if claimed {
            sim.claim(1);
            sim.settle();
        }
        let before = sim.head;
        sim.publish_elsewhere(&prose_of("x start\nEND"));
        assert_ne!(sim.head, before);
        sim.unstall();
        sim.type_at(1, 1, 0, "y ");
        sim.settle();
        sim.open(2);
        sim.settle();
        for device in 0..3 {
            assert_eq!(prose(&sim.content(device)), "y x start\nEND", "{device}");
            assert_eq!(sim.devices[device].status.positions.restarts, 1, "{device}");
        }

        let holder = usize::from(claimed);
        assert!(sim.devices[holder].status.holder);
        sim.crash(holder);
        for _ in 0..3 {
            sim.advance(crate::QUIET_INTERVAL);
        }
        assert_eq!(prose(&sim.head_content()), "y x start\nEND");
        let run = sim.journal.as_ref().expect("a journal").run;
        assert_eq!(run, Run { number: 2, ..FIRST }, "one restart and one merge");
        assert!(sim.errors.is_empty(), "{:?}", sim.errors);
    }
}
