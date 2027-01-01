use super::*;

#[test]
fn a_cure_handed_in_while_a_batch_is_made_ends_the_search() {
    let world = World::new();
    let first = world.hand_in("First", A, "first\n");
    let bad = world.hand_in("Bad", B, "bad\n");
    let last = world.hand_in("Last", "c", "last\n");
    world.ok("orchestrator", &["run"]);
    world.fails();
    world.ok("orchestrator", &["run"]);
    world.ok("orchestrator", &["return", &bad.to_string(), "It broke b"]);

    world.ok("ada", &["next"]);
    let branch = world.state().task(bad).unwrap().branch.clone();
    let git = world.git("ada");
    git.run(&["fetch", "--quiet", "origin", &branch]).unwrap();
    git.run(&["switch", "--quiet", "-C", &branch, "FETCH_HEAD"])
        .unwrap();
    world.write("ada", B, "cured\n");
    world.commit("ada", &branch, "fix: b");
    world.ok("ada", &["review", &bad.to_string(), "pass"]);
    let me = world.directory.join("ada-name");
    *world.github.meanwhile.borrow_mut() = Some(Box::new(move || {
        let factory = Factory {
            git,
            github: &FakeGitHub::default(),
            gallery: &FakeGallery::default(),
            now: 1000,
            me,
        };
        factory.command(&["submit", "done"]).unwrap();
    }));
    world.ok("orchestrator", &["run"]);
    assert_eq!(world.state().search, None);
    assert_eq!(world.state().batch.unwrap().tasks, [first, bad, last]);
}
