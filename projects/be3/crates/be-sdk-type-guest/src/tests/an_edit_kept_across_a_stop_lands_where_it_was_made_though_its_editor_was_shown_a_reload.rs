use super::*;

/// An editor is shown a restart, says so, and types; its device stops before the server has the
/// edit, and keeps both. The session restarts once more meanwhile. Opened again, the replica is
/// given both: the reload the editor was shown is none of this replica's, and the edit lands where
/// it was made.
#[test]
fn an_edit_kept_across_a_stop_lands_where_it_was_made_though_its_editor_was_shown_a_reload() {
    crate::replica::RESTART_LIMIT.with(|limit| limit.set(8));
    let mut sim = Sim::<ProseContent>::new(2, prose_with_undo_module);
    sim.keeps_edits = true;
    sim.publish_elsewhere(&prose_of("one two three four"));
    for device in 0..2 {
        sim.open(device);
        sim.attach(device, 1, true);
    }
    // On its way, so that what the editor says of the restart is kept behind it.
    restart(&mut sim);
    sim.stalled_from = Some(1);
    sim.type_at(1, 1, 3, " and");
    sim.settle();
    sim.deafen(1, 1);
    restart(&mut sim);
    sim.hear(1, 1);
    sim.type_at(1, 1, 11, " or");
    sim.settle();
    let shown = |(_, sent): &(EditorId, FromEditor)| matches!(sent, FromEditor::Shown { .. });
    assert!(sim.devices[1].kept.iter().any(shown), "it says so");
    sim.crash(1);
    sim.held.clear();
    sim.stalled_from = None;
    restart(&mut sim);

    sim.open(1);
    sim.settle();
    for device in 0..2 {
        assert_eq!(prose(&sim.content(device)), "one and two or three four");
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
