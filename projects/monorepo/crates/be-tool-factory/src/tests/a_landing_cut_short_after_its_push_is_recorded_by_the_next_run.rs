use super::*;

#[test]
fn a_landing_cut_short_after_its_push_is_recorded_by_the_next_run() {
    let world = World::new();
    world.hand_in("Change a", A, "a2\n");
    world.ok("orchestrator", &["run"]);
    let tip = world.batch_tip();
    world
        .git("orchestrator")
        .run(&[
            "push",
            "--quiet",
            "origin",
            &format!("{tip}:refs/heads/main"),
        ])
        .unwrap();
    world.ok("orchestrator", &["run"]);
    assert_eq!(world.state().landed.len(), 1);
}
