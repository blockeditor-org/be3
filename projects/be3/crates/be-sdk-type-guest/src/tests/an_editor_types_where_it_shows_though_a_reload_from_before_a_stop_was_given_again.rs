use super::*;

/// A replica opened after a stop, whose editors were shown no reload of it, is given what one said
/// it was shown before the stop. The session restarts, which that editor is not shown yet: what it
/// types is carried from the text it shows.
#[test]
fn an_editor_types_where_it_shows_though_a_reload_from_before_a_stop_was_given_again() {
    crate::replica::RESTART_LIMIT.with(|limit| limit.set(8));
    let mut sim = Sim::<ProseContent>::new(2, prose_with_undo_module);
    sim.keeps_edits = true;
    sim.publish_elsewhere(&prose_of("one two three four"));
    for device in 0..2 {
        sim.open(device);
        sim.attach(device, 1, true);
    }
    sim.given_again = vec![(1, FromEditor::Shown { reloads: 1 })];
    sim.start_over(1);
    sim.deafen(1, 1);
    sim.type_at(0, 1, 0, "zero ");
    restart(&mut sim);
    sim.type_at(1, 1, 3, " and");
    sim.settle();
    sim.hear(1, 1);
    for device in 0..2 {
        assert_eq!(prose(&sim.content(device)), "zero one and two three four");
    }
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
