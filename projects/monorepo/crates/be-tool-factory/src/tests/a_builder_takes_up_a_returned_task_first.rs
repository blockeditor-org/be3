use super::*;

#[test]
fn a_builder_takes_up_a_returned_task_first() {
    let world = World::new();
    let returned = world.hand_in("Change a", A, "a2\n");
    world.ok("orchestrator", &["run"]);
    world.add("=== b: Change b\n");
    world.ok("ada", &["next"]);
    let other = world.state().working("ada").unwrap().id;
    world
        .git("ada")
        .run(&["push", "--quiet", "origin", "HEAD:refs/heads/b/moved"])
        .unwrap();
    world.ok("ada", &["branch", "b/moved"]);
    world.ok("ada", &["review", &other.to_string(), "fail", "not yet"]);
    let was = world.state().task(other).unwrap().clone();

    // Sent back by `run`, it wakes its builder at work, once.
    world.fails();
    world.ok("orchestrator", &["run"]);
    assert_eq!(woken(&world, "session_a"), 1);
    world.add("=== c: More\n");
    assert_eq!(woken(&world, "session_a"), 1);

    let next = world.ok("ada", &["next"]);
    assert!(next.contains(&format!("Task {returned}: ")), "{next}");
    let aside = format!("Task {other} went back to the queue");
    assert!(next.contains(&aside), "{next}");
    let task = world.state().task(other).unwrap().clone();
    assert_eq!(
        task,
        Task {
            stage: Stage::Queued,
            ..was
        }
    );
    let again = world.ok("ada", &["next"]);
    assert!(again.contains(&format!("Task {returned}: ")), "{again}");

    // Even before a more urgent one that anyone may take.
    let sheet = world.ok("orchestrator", &["tasks"]);
    let urgent = sheet.replacen("\n=== ", "\n=== d: Urgent\n\n=== ", 1);
    let urgent = world.sheet(&urgent);
    world.ok("orchestrator", &["tasks", "apply", &urgent]);
    world.redo(A, "a3\n");
    let after = world.ok("ada", &["next"]);
    assert!(after.contains(&format!("Task {other}: ")), "{after}");
    assert!(after.contains("git switch -C b/moved"), "{after}");

    // One that is held does not come first, and wakes nobody until it is released.
    world.ok("orchestrator", &["return", &returned.to_string(), "no"]);
    assert_eq!(woken(&world, "session_a"), 2);
    world.ok("ada", &["next"]);
    world.redo(A, "a4\n");
    world.ok("ada", &["next"]);
    let held = |hold: &str| {
        let sheet = world.ok("orchestrator", &["tasks"]);
        let heading = format!("=== {returned}: Change a\n");
        let lines = sheet.replace("hold: later\n", "");
        let sheet = lines.replace(&heading, &format!("{heading}{hold}"));
        world.ok("orchestrator", &["tasks", "apply", &world.sheet(&sheet)]);
    };
    held("hold: later\n");
    world.ok("orchestrator", &["return", &returned.to_string(), "no"]);
    assert_eq!(woken(&world, "session_a"), 2);
    let next = world.ok("ada", &["next"]);
    assert!(next.contains(&format!("Task {other}: ")), "{next}");
    held("");
    assert_eq!(woken(&world, "session_a"), 3);
}
