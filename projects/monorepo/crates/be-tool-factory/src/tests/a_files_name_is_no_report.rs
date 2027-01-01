use super::*;

/// Two tasks once had "/tmp/report.md" for their reports, which nobody could read.
#[test]
fn a_files_name_is_no_report() {
    let world = World::new();
    world.add("=== a: One\nreview: no\n");
    world.ok("ada", &["next"]);
    let branch = world.state().tasks[0].branch.clone();
    let git = world.git("ada");
    git.run(&["fetch", "--quiet", "origin"]).unwrap();
    git.run(&["reset", "--quiet", "--hard", "origin/main"])
        .unwrap();
    world.write("ada", A, "a2\n");
    world.commit("ada", &branch, "fix: a");

    let there = world.sheet("It works");
    for name in ["/tmp/none/report.md", "report.md", "../report", &there] {
        for arguments in [
            &["submit", name][..],
            &["review", "1", "fail", name],
            &["return", "1", name],
        ] {
            let refused = world.command("ada", arguments).unwrap_err();
            let instead = format!("\"$(cat {name})\"");
            assert!(refused.contains(&instead), "{arguments:?}: {refused}");
        }
    }
    world.ok("ada", &["review", "1", "pass", "LGTM."]);
    world.ok("ada", &["submit", "See report.md. n/a"]);
    assert_eq!(world.state().ready(), [1]);
}
