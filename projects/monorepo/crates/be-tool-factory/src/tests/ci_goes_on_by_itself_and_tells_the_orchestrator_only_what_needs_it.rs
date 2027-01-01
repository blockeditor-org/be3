use super::*;

#[test]
fn ci_goes_on_by_itself_and_tells_the_orchestrator_only_what_needs_it() {
    let world = World::new();
    world.hand_in("Change a", A, "a2\n");
    world.hand_in("Change b", B, "b2\n");
    assert_eq!(world.ci(), "");
    world.passes();
    assert_eq!(world.ci(), "");
    assert_eq!(world.on_main(A), "a2");

    world.hand_in("Change a again", A, "a3\n");
    world.hand_in("Change b again", B, "b3\n");
    world.ci();
    world.fails();
    let notices = world.ci();
    assert!(notices.contains("Batch 2 failed"), "{notices}");

    // Each of these fails by itself. Ada waits, which CI can only have the orchestrator tell her.
    world.ok("ada", &["next"]);
    world.fails();
    let notices = world.ci();
    assert_eq!(
        notices,
        "A builder who waits has a task now. Run: ./scripts/factory run\n"
    );
    assert_eq!(woken(&world, "session_a"), 0);
    world.ok("orchestrator", &["run"]);
    assert_eq!(woken(&world, "session_a"), 1);
    assert_eq!(world.ci(), "");
}
