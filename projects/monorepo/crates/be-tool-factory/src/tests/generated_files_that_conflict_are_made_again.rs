use super::*;

#[test]
fn generated_files_that_conflict_are_made_again() {
    let world = World::new();
    world.hand_in("First", "Cargo.lock", "first\n");
    world.hand_in("Second", "Cargo.lock", "second\n");
    world.ok("orchestrator", &["run"]);
    assert_eq!(world.state().batch.unwrap().tasks, [1, 2]);
    world.passes();
    world.ok("orchestrator", &["run"]);
    assert_eq!(world.on_main("Cargo.lock"), "made");
}
