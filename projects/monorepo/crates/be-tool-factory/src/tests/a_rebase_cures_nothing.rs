use super::*;

#[test]
fn a_rebase_cures_nothing() {
    let world = World::new();
    let one = world.hand_in("One", A, "one\n");
    let two = world.hand_in("Two", B, "two\n");
    world.ok("orchestrator", &["run"]);
    world.fails();
    world.ok("orchestrator", &["run"]);
    assert_eq!(world.state().batch.unwrap().tasks, [one]);

    world.ok("orchestrator", &["return", &two.to_string(), "Is it this?"]);
    world.write("orchestrator", "d", "d\n");
    world.commit("orchestrator", "main", "chore: main moves");
    world.ok("ada", &["next"]);
    world.redo(B, "two\n");
    assert!(world.state().search.is_some());

    world.ok("orchestrator", &["return", &two.to_string(), "It was this"]);
    world
        .git("ada")
        .run(&["fetch", "--quiet", "origin"])
        .unwrap();
    let branch = world.state().task(two).unwrap().branch.clone();
    world.write("ada", B, "cured\n");
    world.commit("ada", &branch, "fix: b");
    // By the orchestrator's word, as well as by its builder's.
    world.ok("orchestrator", &["ready", &two.to_string()]);
    assert_eq!(world.state().search, None);
}
