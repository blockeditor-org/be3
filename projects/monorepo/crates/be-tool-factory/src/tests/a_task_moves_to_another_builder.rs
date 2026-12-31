use super::*;

#[test]
fn a_task_moves_to_another_builder() {
    let world = World::new();
    world.add("=== a: One\n");
    world.ok("ada", &["next"]);
    world.ok("orchestrator", &["leave", "ada"]);
    let state = world.state();
    assert_eq!(state.tasks[0].stage, Stage::Returned);
    world.ok("ada", &["join", "ada", "session_b"]);
    let said = world.ok("ada", &["next"]);
    assert!(said.contains("ada, who worked on it, is gone."), "{said}");
}
