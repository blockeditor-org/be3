use super::*;

#[test]
fn a_plan_goes_with_its_last_task() {
    let world = World::new();
    let plans = || world.state().plans.into_keys().collect::<Vec<_>>();
    world.add(
        "=== plan: big\n\n=== plan: small\n\n=== a: One\nplan: big\n\n=== b: Two\nplan: small\n",
    );
    let sheet = world.ok("orchestrator", &["tasks"]);

    world.ok("ada", &["next"]);
    world.redo(A, "a2\n");
    world.ok("orchestrator", &["run"]);
    assert_eq!(plans(), ["big", "small"]);
    world.passes();
    world.ok("orchestrator", &["run"]);
    assert_eq!(plans(), ["small"]);

    // A sheet written before that still has it, and may give it another task.
    let more = sheet.clone() + "\n=== c: Three\nplan: big\n";
    world.ok("orchestrator", &["tasks", "apply", &world.sheet(&more)]);
    assert_eq!(plans(), ["big", "small"]);

    let sheet = world.ok("orchestrator", &["tasks"]);
    let moved = sheet.replace("\nplan: small\n", "\nplan: big\n");
    world.ok("orchestrator", &["tasks", "apply", &world.sheet(&moved)]);
    assert_eq!(plans(), ["big"]);
}
