use super::*;

#[test]
fn snapshots_ci_accepted_wait_for_approval() {
    let world = World::new();
    world.hand_in("Change a", A, "a2\n");
    world.ok("orchestrator", &["run"]);
    let git = world.git("orchestrator");
    let tip = world.batch_tip();
    git.run(&["switch", "--quiet", "--detach", &tip]).unwrap();
    world.write("orchestrator", "projects/p/crates/a/snapshots/x.png", "new");
    let branch = world.state().batch.unwrap().branch;
    world.commit(
        "orchestrator",
        &branch,
        "style: apply the fixes from ./scripts/verify",
    );
    world.passes();
    let notices = world.ci();
    assert!(notices.contains("run: ./scripts/factory run"), "{notices}");
    assert!(!notices.contains("x.png"), "{notices}");
    let said = world.ok("orchestrator", &["run"]);
    assert!(said.contains("DECISION"), "{said}");
    assert!(said.contains("snapshots/x.png"), "{said}");
    assert_eq!(world.on_main(A), "a");
    world.ok("orchestrator", &["approve"]);
    world.ok("orchestrator", &["run"]);
    assert_eq!(world.on_main(A), "a2");
}
