use super::*;

#[test]
fn a_hand_in_wakes_an_orchestrator_with_nothing_to_land() {
    let world = World::new();
    world.ok("orchestrator", &["run"]);
    world.hand_in("Change a", A, "a2\n");
    assert_eq!(woken(&world, "session_o"), 1);
}
