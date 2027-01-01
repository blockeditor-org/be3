use super::*;

#[test]
fn a_batch_is_made_again_when_main_moved() {
    let world = World::new();
    world.hand_in("Change a", A, "a2\n");
    world.ok("orchestrator", &["run"]);
    world.passes();
    world.write("orchestrator", "by-hand", "x\n");
    world.commit("orchestrator", "main", "fix: by hand");
    let said = world.ok("orchestrator", &["run"]);
    assert!(said.contains("main moved"), "{said}");
    assert_eq!(world.state().batch.unwrap().number, 2);
    assert_eq!(woken(&world, "session_o"), 0);
    world.passes();
    world.ok("orchestrator", &["run"]);
    assert_eq!(world.on_main("by-hand"), "x");
    assert_eq!(world.on_main(A), "a2");
}
