use super::*;

/// An editor is not shown two restarts, nor its replica opened again after them: what it types
/// lands beside the text it shows it beside.
#[test]
fn an_editor_several_reloads_behind_a_reopening_types_where_it_shows() {
    crate::replica::RESTART_LIMIT.with(|limit| limit.set(8));
    let mut sim = Sim::<ProseContent>::new(2, prose_with_undo_module);
    sim.keeps_edits = true;
    sim.publish_elsewhere(&prose_of("one two three four"));
    for device in 0..2 {
        sim.open(device);
        sim.attach(device, 1, true);
    }
    sim.erase(1, 1, 0..4);
    sim.settle();
    sim.deafen(1, 1);
    sim.type_at(0, 1, 0, "zero ");
    restart(&mut sim);
    restart(&mut sim);
    sim.reopen(1);
    sim.type_at(1, 1, 4, "and ");
    sim.settle();
    sim.hear(1, 1);
    for device in 0..2 {
        assert_eq!(prose(&sim.content(device)), "zero two and three four");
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
