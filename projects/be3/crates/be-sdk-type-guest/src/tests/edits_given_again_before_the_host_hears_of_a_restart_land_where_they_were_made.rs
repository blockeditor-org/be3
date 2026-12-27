use super::*;

/// The session restarts while a device's edits are on their way, and its replica is opened again
/// before the host hears what became of them: the host gives them again as made on what it last
/// heard of, which is what they are carried from, with one typed since. So it does when the
/// module stopped, and the first replica in its next one was opened given none of them.
#[test]
fn edits_given_again_before_the_host_hears_of_a_restart_land_where_they_were_made() {
    for stops in [false, true] {
        lands(stops);
    }
}

fn lands(stops: bool) {
    crate::replica::RESTART_LIMIT.with(|limit| limit.set(8));
    let mut sim = Sim::<ProseContent>::new(2, prose_with_undo_module);
    sim.keeps_edits = true;
    sim.publish_elsewhere(&prose_of("one two three four"));
    for device in 0..2 {
        sim.open(device);
        sim.attach(device, 1, true);
    }
    sim.type_at(0, 1, 0, "zero ");
    sim.settle();
    sim.stalled_from = Some(1);
    sim.type_at(1, 1, "zero one".len(), " and");
    sim.settle();
    let made_on = sim.devices[1].made_on;
    let carried = sim.devices[1].carried.clone();
    restart(&mut sim);
    assert_ne!(sim.devices[1].made_on, made_on);

    sim.devices[1].made_on = made_on;
    sim.devices[1].carried = carried;
    sim.held.clear();
    sim.stalled_from = None;
    match stops {
        false => sim.reopen(1),
        true => {
            sim.crash(1);
            sim.open_until_it_joins(1, 1);
        }
    }
    for device in 0..2 {
        assert_eq!(prose(&sim.content(device)), "zero one and two three four");
    }
    assert!(sim.errors.is_empty(), "{:?}", sim.errors);
}

/// The first device types and erases enough that the session restarts.
fn restart(sim: &mut Sim<ProseContent>) {
    let before = sim.devices[0].status.positions.restarts;
    for round in 0..20 {
        let typed = format!("scratch {round} ");
        sim.type_at(0, 1, 0, &typed);
        sim.erase(0, 1, 0..typed.len());
    }
    sim.settle();
    sim.advance(crate::QUIET_INTERVAL);
    assert!(sim.devices[0].status.positions.restarts > before);
}
