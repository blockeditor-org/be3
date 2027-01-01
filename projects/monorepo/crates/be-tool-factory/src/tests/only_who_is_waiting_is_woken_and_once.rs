use super::*;

#[test]
fn only_who_is_waiting_is_woken_and_once() {
    let world = World::new();
    world.ok("ada", &["next"]);
    assert_eq!(woken(&world, "session_a"), 0);
    world.add("=== a: One\n\n=== b: Two\n");
    assert_eq!(woken(&world, "session_a"), 1);
    world.add("=== c: Three\n");
    assert_eq!(woken(&world, "session_a"), 1);

    // The orchestrator has not run yet, so it is awake.
    world.ok("ada", &["next"]);
    world.redo(A, "a2\n");
    assert_eq!(woken(&world, "session_o"), 0);
    world.ok("orchestrator", &["run"]);
    // While CI verifies, CI wakes it, unless that is long overdue.
    world.ok("ada", &["next"]);
    world.redo(B, "b2\n");
    assert_eq!(woken(&world, "session_o"), 0);
    world
        .command_at("ada", &["next"], 1000 + 3 * 60 * 60)
        .unwrap();
    assert_eq!(woken(&world, "session_o"), 1);
}
