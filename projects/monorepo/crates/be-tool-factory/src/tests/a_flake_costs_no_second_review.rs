use super::*;

#[test]
fn a_flake_costs_no_second_review() {
    let world = World::new();
    world.write("orchestrator", A, "1\n2\n3\n4\n5\n6\n7\n8\n9\n");
    world.commit("orchestrator", "main", "chore: more lines");
    let id = world.hand_in("Change a", A, "1\n2\n3\n4\n5\n6\n7\n8\nnine\n");
    world.ok("orchestrator", &["run"]);
    world.fails();
    world.ok("orchestrator", &["run"]);
    let back = world.ok("ada", &["next"]);
    assert!(back.contains("it is a flake"), "{back}");

    // Rebased onto a main where the same file changed elsewhere, it says what it said.
    world.write("orchestrator", A, "0\n1\n2\n3\n4\n5\n6\n7\n8\n9\n");
    world.commit("orchestrator", "main", "fix: a zero");
    let git = world.git("ada");
    let branch = world.state().task(id).unwrap().branch.clone();
    git.run(&["fetch", "--quiet", "origin"]).unwrap();
    git.run(&["rebase", "--quiet", "origin/main"]).unwrap();
    git.run(&["push", "--quiet", "--force", "origin", &branch])
        .unwrap();
    world.ok("ada", &["submit", "The failure was a flake"]);
    assert_eq!(world.state().ready(), [id]);

    // With other line ends or anything else in it, or sent back by the orchestrator, it is reviewed anew.
    world.ok("orchestrator", &["run"]);
    world.fails();
    world.ok("orchestrator", &["run"]);
    let next = world.ok("ada", &["next"]);
    assert!(next.contains("not if you only rebase it"), "{next}");
    world.write("ada", A, "0\n1\n2\n3\n4\n5\n6\n7\n8\nnine\r\n");
    world.commit("ada", &branch, "fix: another line end");
    assert!(world.command("ada", &["submit", "x"]).is_err());
    world.write("ada", B, "b2\n");
    world.commit("ada", &branch, "fix: b too");
    let more = world.command("ada", &["submit", "x"]).unwrap_err();
    assert!(more.contains("new commits reviewed"), "{more}");
    world.ok("ada", &["review", "1", "pass"]);
    world.ok("ada", &["submit", "x"]);
    world.ok("orchestrator", &["return", "1", "The review missed this"]);
    world.ok("ada", &["next"]);
    let again = world.command("ada", &["submit", "x"]).unwrap_err();
    assert!(again.contains("not reviewed yet"), "{again}");
}
