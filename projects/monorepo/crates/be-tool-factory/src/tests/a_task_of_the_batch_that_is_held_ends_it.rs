use super::*;

#[test]
fn a_task_of_the_batch_that_is_held_ends_it() {
    let world = World::new();
    world.hand_in("Change a", A, "a2\n");
    world.hand_in("Change b", B, "b2\n");
    world.ok("orchestrator", &["run"]);
    let sheet = world.ok("orchestrator", &["tasks"]).replace(
        "=== 1: Change a\n",
        "=== 1: Change a\nhold: the user is unsure\n",
    );
    let said = world.ok("orchestrator", &["tasks", "apply", &world.sheet(&sheet)]);
    assert!(said.contains("which is over"), "{said}");
    assert_eq!(*world.github.closed.borrow(), [2]);
    world.ok("orchestrator", &["run"]);
    assert_eq!(world.state().batch.unwrap().tasks, [2]);
}
