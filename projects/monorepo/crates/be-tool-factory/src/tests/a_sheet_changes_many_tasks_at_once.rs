use super::*;

#[test]
fn a_sheet_changes_many_tasks_at_once() {
    let world = World::new();
    world
        .add("=== a: One\n\nThe body.\n\\=== not a task\n\n=== b: Two\nafter: a\n\n=== c: Three\n");
    let sheet = world.ok("orchestrator", &["tasks"]);
    assert!(
        sheet.contains("=== 2: Two\n# queued\nafter: 1\n"),
        "{sheet}"
    );
    assert!(sheet.contains("\nThe body.\n\\=== not a task\n"), "{sheet}");
    let same = world.ok("orchestrator", &["tasks", "apply", &world.sheet(&sheet)]);
    assert_eq!(same.trim(), "");

    // Added and begun after the sheet was written.
    world.ok("ada", &["next"]);
    world.add("=== d: Four\n");
    let revision = sheet::revision(&sheet).unwrap();
    let edited = format!(
        "# revision: {revision}\n=== 3: Three\nhold: for the user\n\n=== new: New\nafter: 3\n\n=== 1: One\n\nAnother body.\n"
    );
    let said = world.ok("orchestrator", &["tasks", "apply", &world.sheet(&edited)]);
    assert!(said.contains("Dropped 2: Two"), "{said}");
    assert!(
        said.contains("session_id session_a and message: Task 1 changed"),
        "{said}"
    );
    let state = world.state();
    let ids: Vec<u64> = state.tasks.iter().map(|task| task.id).collect();
    assert_eq!(ids, [3, 5, 1, 4]);
    assert_eq!(state.task(5).unwrap().after, [3]);
    assert_eq!(state.task(1).unwrap().builder.as_deref(), Some("ada"));
    assert_eq!(state.task(1).unwrap().body, "Another body.");
}
