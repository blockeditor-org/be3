use super::*;

#[test]
fn a_hand_in_is_passed_on_by_message_when_ci_cannot_be_started() {
    let world = World::new();
    *world.github.started.borrow_mut() = Err("HTTP 403".to_owned());
    world.hand_in("Change a", A, "a2\n");
    assert_eq!(woken(&world, "session_o"), 1);
    // The orchestrator is awake itself.
    let said = world.ok("orchestrator", &["ready", "1"]);
    assert!(said.contains("Now run: ./scripts/factory run"), "{said}");
    assert_eq!(woken(&world, "session_o"), 1);
}
