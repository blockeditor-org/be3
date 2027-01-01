use super::*;

/// A `scripts/buck` that keeps what it was given beside the checkout, and fails where there is a
/// file that does not build.
const BUCK: &str = "\
echo \"$@\" > ../built
if grep -q broken projects/p/crates/a/a.rs; then
    echo 'Action failed: root//projects/p/crates/a:a (rustc)' >&2
    echo 'error: a is broken' >&2
    exit 3
fi
";

#[test]
fn what_a_task_changed_builds_before_it_is_handed_in() {
    let world = World::new();
    world
        .git("orchestrator")
        .run(&["switch", "-q", "main"])
        .unwrap();
    world.write("orchestrator", "scripts/buck", BUCK);
    world.write("orchestrator", A, "pub fn told() {}\n");
    world.write("orchestrator", B, "fn b() { a::told() }\n");
    world.write("orchestrator", "projects/p/crates/c/c.rs", "fn c() {}\n");
    world.commit("orchestrator", "main", "chore: crates");
    world.add("=== a: One\nbuilder: ada\n");
    world.ok("ada", &["next"]);
    let branch = world.state().working("ada").unwrap().branch.clone();
    let git = world.git("ada");
    git.run(&["fetch", "--quiet", "origin"]).unwrap();
    git.run(&["switch", "-q", "--no-track", "-C", &branch, "origin/main"])
        .unwrap();

    world.write("ada", A, "pub fn told(broken: u32) {}\n");
    world.commit("ada", &branch, "fix: a");
    world.ok("ada", &["review", "1", "pass"]);
    let failed = world.command("ada", &["submit", "done"]).unwrap_err();
    assert!(failed.contains("CI: projects/p/crates/a\n"), "{failed}");
    assert!(failed.contains("error: a is broken"), "{failed}");
    assert!(world.state().ready().is_empty());

    world.write("ada", A, "pub fn told(mended: u32) {}\n");
    world.commit("ada", &branch, "fix: a, whole");
    world.ok("ada", &["review", "1", "pass"]);
    world.write("ada", A, "more\n");
    let dirty = world.command("ada", &["submit", "done"]).unwrap_err();
    assert!(dirty.contains("not committed"), "{dirty}");
    git.run(&["checkout", "-q", "--", A]).unwrap();
    git.run(&["switch", "-q", "--detach", "origin/main"])
        .unwrap();
    let elsewhere = world.command("ada", &["submit", "done"]).unwrap_err();
    assert!(elsewhere.contains("no worktree"), "{elsewhere}");

    // Another worktree has it.
    git.run(&["worktree", "add", "-q", "../builds", &branch])
        .unwrap();
    world.ok("ada", &["submit", "done"]);
    assert_eq!(world.state().ready(), [1]);
    let built = std::fs::read_to_string(world.directory.join("built")).unwrap();
    let crates = "-- --crate projects/p/crates/a --naming projects/p/crates/b\n";
    assert!(built.ends_with(crates), "{built}");
}
