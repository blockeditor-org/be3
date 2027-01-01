use super::*;

#[test]
fn ci_is_started_when_there_is_something_to_land() {
    let world = World::new();
    world.add("=== a: One\n");
    assert_eq!(world.started(), 0);
    world.hand_in("Change b", B, "b2\n");
    assert_eq!(world.started(), 1);
    world.ci();
    assert_eq!(world.started(), 1);
    // While CI verifies, its end goes on, unless that is long overdue.
    let id = world.hand_in("Change c", "c", "c\n").to_string();
    assert_eq!(world.started(), 1);
    world
        .command_at("orchestrator", &["ready", &id], 1000 + 3 * 60 * 60)
        .unwrap();
    assert_eq!(world.started(), 2);
    world.ok("orchestrator", &["approve"]);
    assert_eq!(world.started(), 3);
    let batch = world.state().batch.unwrap().tasks[0].to_string();
    world.ok("orchestrator", &["return", &batch, "No"]);
    assert_eq!(world.started(), 4);
    assert_eq!(woken(&world, "session_o"), 0);
}
