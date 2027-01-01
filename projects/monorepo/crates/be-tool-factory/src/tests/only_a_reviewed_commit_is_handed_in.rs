use super::*;

#[test]
fn only_a_reviewed_commit_is_handed_in() {
    let world = World::new();
    world.add("=== a: One\n");
    world.ok("ada", &["next"]);
    let branch = world.state().tasks[0].branch.clone();
    let git = world.git("ada");
    git.run(&["fetch", "--quiet", "origin"]).unwrap();
    git.run(&["reset", "--quiet", "--hard", "origin/main"])
        .unwrap();
    world.write("ada", A, "a2\n");
    world.commit("ada", &branch, "fix: a");
    assert!(world.command("ada", &["submit", "x"]).is_err());
    world.ok("ada", &["review", "1", "fail", "it is wrong"]);
    let failed = world.command("ada", &["submit", "x"]).unwrap_err();
    assert!(failed.contains("it is wrong"), "{failed}");
    world.ok("ada", &["review", "1", "pass"]);
    world.write("ada", A, "a3\n");
    world.commit("ada", &branch, "fix: a more");
    let moved = world.command("ada", &["submit", "x"]).unwrap_err();
    assert!(moved.contains("new commits reviewed"), "{moved}");
    world.ok("orchestrator", &["ready", "1"]);
    assert_eq!(world.state().ready(), [1]);
}
