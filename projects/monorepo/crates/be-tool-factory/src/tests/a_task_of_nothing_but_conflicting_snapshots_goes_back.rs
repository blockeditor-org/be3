use super::*;

#[test]
fn a_task_of_nothing_but_conflicting_snapshots_goes_back() {
    let world = World::new();
    world.hand_in("First", PAINTING, "first\n");
    world.hand_in("Second", PAINTING, "second\n");
    world.ok("orchestrator", &["run"]);
    assert_eq!(world.state().batch.unwrap().tasks, [1]);
    let again = world.ok("ada", &["next"]);
    assert!(
        again.contains("tell the orchestrator to drop it"),
        "{again}"
    );
}
