use super::*;

#[test]
fn a_review_is_of_what_the_task_said() {
    let world = World::new();
    world.add("=== a: One\n");
    world.ok("ada", &["next"]);
    let branch = world.state().tasks[0].branch.clone();
    world.write("ada", A, "a2\n");
    world.commit("ada", &branch, "fix: a");
    world.ok("ada", &["review", "1", "pass"]);
    let sheet = world.ok("orchestrator", &["tasks"]) + "\nMore than that.\n";
    world.ok("orchestrator", &["tasks", "apply", &world.sheet(&sheet)]);
    let changed = world.command("ada", &["submit", "x"]).unwrap_err();
    assert!(changed.contains("not reviewed yet"), "{changed}");
}
