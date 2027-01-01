use super::*;

#[test]
fn a_task_may_take_no_review() {
    let world = World::new();
    world.add("=== a: One\nreview: no\n\n=== b: Two\n");
    let sheet = world.ok("orchestrator", &["tasks"]);
    assert_eq!(sheet.matches("\nreview: no\n").count(), 1, "{sheet}");
    assert!(world.ok("ada", &["status"]).contains(", no review]"));
    let next = world.ok("ada", &["next"]);
    assert!(next.contains("It takes no review."), "{next}");
    assert!(!next.contains("reviewer.md"), "{next}");

    let branch = world.state().tasks[0].branch.clone();
    let git = world.git("ada");
    git.run(&["fetch", "--quiet", "origin"]).unwrap();
    git.run(&["reset", "--quiet", "--hard", "origin/main"])
        .unwrap();
    world.write("ada", A, "a2\n");
    world.commit("ada", &branch, "fix: a");
    world.ok("ada", &["submit", "done"]);
    assert_eq!(world.state().ready(), [1]);

    // The other is told when it needs none any more.
    world.ok("ada", &["next"]);
    let sheet = world.ok("orchestrator", &["tasks"]);
    let edited = sheet.replace("=== 2: Two\n", "=== 2: Two\nreview: no\n");
    let said = world.ok("orchestrator", &["tasks", "apply", &world.sheet(&edited)]);
    assert!(said.contains("Task 2 changed"), "{said}");
    assert!(world.state().task(2).unwrap().no_review);

    let yes = world.sheet("=== c: Three\nreview: yes\n");
    assert!(
        world
            .command("orchestrator", &["tasks", "add", &yes])
            .is_err()
    );
}
