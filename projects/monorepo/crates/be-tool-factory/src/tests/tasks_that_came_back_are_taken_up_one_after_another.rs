use super::*;

#[test]
fn tasks_that_came_back_are_taken_up_one_after_another() {
    let world = World::new();
    let first = world.hand_in("Change a", A, "a2\n");
    let second = world.hand_in("Change b", B, "b2\n");
    world.add("=== c: More\n");
    world.ok("ada", &["next"]);
    for id in [first, second] {
        world.ok("orchestrator", &["return", &id.to_string(), "not so"]);
    }
    assert_eq!(woken(&world, "session_a"), 2);
    for _ in 0..2 {
        world.ok("ada", &["next"]);
        assert_eq!(world.state().working("ada").unwrap().id, first);
    }
    assert_eq!(world.state().task(second).unwrap().stage, Stage::Returned);
    world.redo(A, "a3\n");
    world.ok("ada", &["next"]);
    assert_eq!(world.state().working("ada").unwrap().id, second);
    world.redo(B, "b3\n");
    world.ok("ada", &["next"]);
    assert_eq!(world.state().working("ada").unwrap().title, "More");
    assert_eq!(woken(&world, "session_a"), 2);
}
