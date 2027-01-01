use super::*;

#[test]
fn a_task_added_as_ready_wakes_nobody() {
    let world = World::new();
    world.ok("ada", &["next"]);
    let why = world.sheet("=== a: Change a\nbranch: by-hand\nready:\n");
    let why = world.command("orchestrator", &["tasks", "add", &why]);
    assert!(why.unwrap_err().contains("why it is ready"));
    let sheet = "=== a: Change a\nbranch: by-hand\nready: the user made it\n";
    let sheet = world.sheet(sheet);
    let missing = world.command("orchestrator", &["tasks", "add", &sheet]);
    assert!(missing.unwrap_err().contains("by-hand is not pushed"));
    assert!(world.state().tasks.is_empty());

    world.write("orchestrator", A, "a2\n");
    world.commit("orchestrator", "by-hand", "fix: a");
    let said = world.ok("orchestrator", &["tasks", "add", &sheet]);
    assert!(said.contains("Now run: ./scripts/factory run"), "{said}");
    assert_eq!(woken(&world, "session_a"), 0);
    assert!(world.ok("ada", &["status"]).contains("ada waits"));
    world.ok("orchestrator", &["run"]);
    world.passes();
    world.ok("orchestrator", &["run"]);
    assert_eq!(world.on_main(A), "a2");

    // One who was woken and never told is named.
    world.add("=== b: Two\n");
    let status = world.ok("orchestrator", &["status"]);
    assert!(status.contains("ada is awake with NO TASK"), "{status}");

    let sheet = world.ok("orchestrator", &["tasks"]);
    let sheet = world.sheet(&sheet.replace("Two\n", "Two\nready: now\n"));
    let old = world.command("orchestrator", &["tasks", "apply", &sheet]);
    assert!(old.unwrap_err().contains("./scripts/factory ready 2"));
}
