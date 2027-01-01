use super::*;

#[test]
fn snapshots_ci_accepted_wait_for_approval() {
    let world = World::new();
    world.hand_in("Change a", A, "a2\n");
    world.ok("orchestrator", &["run"]);
    world.ci_writes(&[("projects/p/crates/a/snapshots/x.png", "new")]);
    world.passes();
    let said = world.ok("orchestrator", &["run"]);
    assert!(said.contains("DECISION"), "{said}");
    assert!(said.contains("snapshots/x.png"), "{said}");
    assert_eq!(world.on_main(A), "a");
    world.ok("orchestrator", &["approve"]);
    world.ok("orchestrator", &["run"]);
    assert_eq!(world.on_main(A), "a2");
}
