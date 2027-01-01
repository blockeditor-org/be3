use super::*;

#[test]
fn a_subagent_is_a_member_like_any_other() {
    let world = World::new();
    // On the orchestrator's machine, in a worktree of its own.
    let orchestrator = world.git("orchestrator");
    orchestrator
        .run(&["worktree", "add", "--quiet", "--detach", "../sub"])
        .unwrap();
    let sub = |arguments: &[&str]| {
        let factory = Factory {
            git: world.git("sub"),
            github: &world.github,
            gallery: &FakeGallery::default(),
            now: 1000,
            me: world.directory.join("orchestrator-name"),
        };
        factory.command(arguments).unwrap()
    };
    sub(&["join", "sub", "a1b2"]);
    assert!(sub(&["next"]).contains("No task is ready for you"));
    world.ok("orchestrator", &["run"]);

    // The orchestrator reaches it, and others only through the orchestrator.
    let direct = "Now call SendMessage with to a1b2 and message: Run: ./scripts/factory next";
    let said = world.add("=== a: One\nbuilder: sub\n");
    assert!(said.contains(direct), "{said}");
    sub(&["next"]);
    let text = "Task 1 changed";
    let state = world.state();
    let through = state.message(Some("ada"), "sub", text).unwrap();
    assert!(
        through.contains(
            "session_id session_o and message: Call SendMessage with to a1b2 and message: Task 1"
        ),
        "{through}"
    );

    world.write("sub", A, "a2\n");
    world.commit("sub", &state.tasks[0].branch, "fix: a");
    sub(&["review", "1", "pass"]);
    let said = sub(&["submit", "done"]);
    assert!(
        said.contains("Now call SendMessage with to main and message: Run: ./scripts/factory run"),
        "{said}"
    );
    assert_eq!(world.state().ready(), [1]);
}
