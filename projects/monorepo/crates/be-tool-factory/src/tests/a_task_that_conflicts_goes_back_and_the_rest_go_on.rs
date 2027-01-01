use super::*;

#[test]
fn a_task_that_conflicts_goes_back_and_the_rest_go_on() {
    let world = World::new();
    world.hand_in("First", A, "first\n");
    let second = world.hand_in("Second", A, "second\n");
    world.hand_in("Third", B, "third\n");
    world.ok("ada", &["next"]);
    let said = world.ok("orchestrator", &["run"]);
    assert!(said.contains(&format!("Sent task {second} back")), "{said}");
    assert_eq!(world.state().batch.unwrap().tasks, [1, 3]);
    assert_eq!(woken(&world, "session_a"), 1);
    let again = world.ok("ada", &["next"]);
    assert!(
        again.contains("conflicts in projects/p/crates/a/a.rs"),
        "{again}"
    );
}
