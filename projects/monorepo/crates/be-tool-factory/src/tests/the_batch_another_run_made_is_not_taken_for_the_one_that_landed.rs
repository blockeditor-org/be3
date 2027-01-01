use super::*;

#[test]
fn the_batch_another_run_made_is_not_taken_for_the_one_that_landed() {
    let world = World::new();
    world.hand_in("Change a", A, "a2\n");
    world.ok("orchestrator", &["run"]);
    world.passes();
    world.hand_in("Change b", B, "b2\n");
    world.ok("orchestrator", &["run"]);
    let mut state = world.state();
    assert_eq!(state.batch.as_ref().unwrap().number, 2);
    assert_eq!(state.land(1, "a run that landed batch 1 too", 1000), []);
    assert_eq!(state, world.state());
}
