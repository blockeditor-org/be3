use super::*;

/// The session restarts, which counts positions anew, before an editor is shown it: what it
/// types meanwhile names the text it shows by the positions before, which name other text now.
/// It lands where the editor made it.
#[test]
fn an_edit_made_before_a_restart_its_editor_was_not_shown_lands_where_it_was_made() {
    crate::replica::RESTART_LIMIT.with(|limit| limit.set(8));
    let mut sim = Sim::<ProseContent>::new(1, prose_with_undo_module);
    sim.publish_elsewhere(&prose_of("one two three four"));
    sim.open(0);
    sim.attach(0, 1, true);
    sim.erase(0, 1, 0..4);
    for round in 0..20 {
        sim.type_at(0, 1, 0, &format!("scratch {round} "));
        let typed = sim.typed(0, 1).find("two").unwrap();
        sim.erase(0, 1, 0..typed);
    }
    sim.settle();
    sim.deafen(0, 1);
    sim.advance(crate::QUIET_INTERVAL);
    assert!(sim.devices[0].status.positions.restarts > 0, "it restarted");
    sim.type_at(0, 1, 4, "and ");
    sim.settle();
    sim.hear(0, 1);
    assert_eq!(prose(&sim.content(0)), "two and three four");
    assert_eq!(sim.typed(0, 1), "two and three four");
}
