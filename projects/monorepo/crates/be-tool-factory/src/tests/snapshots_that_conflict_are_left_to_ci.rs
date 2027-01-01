use super::*;

#[test]
fn snapshots_that_conflict_are_left_to_ci() {
    let world = World::new();
    world.hand_in("First", PAINTING, "first\n");
    world.hand_in_all("Second", &[(PAINTING, Some("second\n")), (B, Some("b2\n"))]);
    world.ok("orchestrator", &["run"]);
    assert_eq!(world.state().batch.unwrap().tasks, [1, 2]);
    let tip = world.batch_tip();
    let batch = world.git("orchestrator");
    let painting = batch.run(&["show", &format!("{tip}:{PAINTING}")]);
    assert_eq!(painting.unwrap(), "first");

    let other = "projects/p/crates/a/snapshots/other.paint";
    world.ci_writes(&[(PAINTING, "both\n"), (other, "other\n")]);
    world.passes();
    let said = world.ok("orchestrator", &["run"]);
    assert!(said.contains("DECISION"), "{said}");
    assert!(said.contains(other), "{said}");
    assert!(!said.contains(PAINTING), "{said}");

    // Another checkout takes over, which has neither task's commits.
    let here = world.directory.join("orchestrator");
    std::fs::remove_dir_all(&here).unwrap();
    world.checkout("orchestrator");
    world.ci_writes(&[(PAINTING, "both again\n")]);
    std::fs::remove_file(here.join(other)).unwrap();
    world.ci_writes(&[]);
    world.passes();
    world.ok("orchestrator", &["run"]);
    assert_eq!(world.on_main(PAINTING), "both again");
    assert_eq!(world.on_main(B), "b2");
}
