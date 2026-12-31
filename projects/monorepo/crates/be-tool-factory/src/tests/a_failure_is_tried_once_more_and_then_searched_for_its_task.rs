use super::*;

#[test]
fn a_failure_is_tried_once_more_and_then_searched_for_its_task() {
    let world = World::new();
    world.hand_in("Good", A, "good\n");
    let bad = world.hand_in("Bad", B, "bad\n");
    world.hand_in("Good too", "c", "good\n");
    world.ok("orchestrator", &["run"]);
    world.fails(false);
    world.ok("orchestrator", &["run"]);
    assert_eq!(*world.github.reruns.borrow(), [5]);

    // Its package failed, so the others are verified without it.
    *world.github.log.borrow_mut() =
        "2026-12-30T13:28:30.8Z Action failed: root//projects/p/crates/b:test (x) (test_run)\nassertion failed\n".to_owned();
    world.fails(true);
    world.ok("orchestrator", &["run"]);
    assert_eq!(world.state().batch.unwrap().tasks, [1, 3]);
    world.passes();
    world.ok("orchestrator", &["run"]);
    // Then it alone, which fails, and only now goes back.
    assert_eq!(world.state().batch.unwrap().tasks, [bad]);
    world.fails(true);
    let said = world.ok("orchestrator", &["run"]);
    assert!(said.contains("Sent task 2 back"), "{said}");
    let task = world.state().task(bad).unwrap().clone();
    assert!(task.returned.unwrap().contains("\nassertion failed\n"));
    assert_eq!(world.state().search, None);
}
