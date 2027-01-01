use super::*;

const NOTE: &str = "The design: https://example.com\n=== Not a heading";

#[test]
fn a_plans_tasks_share_its_note() {
    let world = World::new();
    let said = world.add(
        "=== plan: big\n\nThe design: https://example.com\n\\=== Not a heading\n\n=== a: One\nplan: big\n\nThe work.\n\n=== b: Two\n\n=== plan: none\n",
    );
    assert!(said.contains("Added the plan big"), "{said}");
    assert!(said.contains("No task is of the plan none"), "{said}");
    assert_eq!(
        world.state().plans,
        BTreeMap::from([("big".to_owned(), NOTE.to_owned())])
    );
    let shared =
        format!("The work.\n\nIt is a step of the plan big, whose tasks share this:\n{NOTE}\n");
    assert!(world.ok("ada", &["next"]).contains(&shared));
    assert!(world.ok("ada", &["show", "1"]).contains(&shared));
    assert!(!world.ok("ada", &["show", "2"]).contains("plan"));
    assert!(world.ok("ada", &["status"]).contains(", ada, plan big]"));

    // A sheet of tasks alone finds the plan where it is, and one that is edited keeps what it says.
    world.add("=== c: Three\nplan: big\n");
    let sheet = world.ok("orchestrator", &["tasks"]);
    let same = world.ok("orchestrator", &["tasks", "apply", &world.sheet(&sheet)]);
    assert_eq!(same.trim(), "");

    // Its note is part of each of its tasks: who works on one is told, and reviews are of it.
    world.write("ada", A, "a2\n");
    let branch = world.state().task(1).unwrap().branch.clone();
    world.commit("ada", &branch, "fix: a");
    world.ok("ada", &["review", "1", "pass"]);
    let edited = sheet.replace("https://example.com", "https://example.com/2");
    let said = world.ok("orchestrator", &["tasks", "apply", &world.sheet(&edited)]);
    assert!(said.contains("Changed the plan big"), "{said}");
    assert_eq!(said.matches("Task 1 changed").count(), 1, "{said}");
    assert!(
        world
            .command("ada", &["submit", "x"])
            .unwrap_err()
            .contains("not reviewed yet")
    );
}
