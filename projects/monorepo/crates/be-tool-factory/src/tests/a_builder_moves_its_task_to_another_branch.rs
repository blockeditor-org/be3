use super::*;

#[test]
fn a_builder_moves_its_task_to_another_branch() {
    let world = World::new();
    world.add("=== a: Another\nbranch: b/other\nhold: not now\n");
    let id = world.hand_in("Change a", A, "a2\n");
    world.ok("orchestrator", &["run"]);
    let git = world.git("ada");
    let push = |branch: &str| {
        let to = format!("HEAD:refs/heads/{branch}");
        git.run(&["push", "--quiet", "origin", &to]).unwrap();
    };
    push("b/other");
    push("b/rebased");

    // In a batch it is the factory's.
    assert!(world.command("ada", &["branch", "b/rebased"]).is_err());
    world.fails();
    world.ok("orchestrator", &["run"]);
    world.ok("ada", &["next"]);

    let missing = world.command("ada", &["branch", "b/nowhere"]).unwrap_err();
    assert!(missing.contains("not pushed"), "{missing}");
    let taken = world.command("ada", &["branch", "b/other"]).unwrap_err();
    assert!(taken.contains("is task 1's"), "{taken}");

    // Rebased, its review still holds on the new branch.
    world.write("orchestrator", B, "b2\n");
    world.commit("orchestrator", "main", "fix: b");
    git.run(&["fetch", "--quiet", "origin"]).unwrap();
    git.run(&["switch", "--quiet", "-c", "b/rebased-2"])
        .unwrap();
    git.run(&["rebase", "--quiet", "origin/main"]).unwrap();
    push("b/rebased-2");
    world.ok("ada", &["branch", "b/rebased-2"]);
    world.ok("ada", &["submit", "rebased"]);
    let task = world.state().task(id).unwrap().clone();
    assert_eq!(task.branch, "b/rebased-2");
    assert_eq!(
        task.commit,
        Some(git.needed_tip("b/rebased-2").unwrap()),
        "what lands is the new branch's tip"
    );
}
