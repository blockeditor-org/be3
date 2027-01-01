use super::*;

#[test]
fn a_cured_task_ends_the_search() {
    let world = World::new();
    let first = world.hand_in("First", A, "first\n");
    let bad = world.hand_in("Bad", B, "bad\n");
    let last = world.hand_in("Last", "c", "last\n");
    world.ok("orchestrator", &["run"]);
    world.fails();
    world.ok("orchestrator", &["run"]);
    // The log showed whose fault it is before the search did.
    world.ok("orchestrator", &["return", &bad.to_string(), "It broke b"]);
    world.ok("orchestrator", &["run"]);
    assert_eq!(world.state().batch.unwrap().tasks, [first]);
    assert!(world.state().search.is_some());

    world.ok("ada", &["next"]);
    world.redo(B, "cured\n");
    assert_eq!(world.state().search, None);
    let new = world.hand_in("New", "d", "new\n");
    world.passes();
    world.ok("orchestrator", &["run"]);
    assert_eq!(world.state().batch.unwrap().tasks, [bad, last, new]);
}
