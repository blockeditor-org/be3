use super::*;

/// A `snapshots/` outside a package, as of a frozen format, is code: CI accepts nothing there.
#[test]
fn a_task_that_conflicts_in_more_than_snapshots_goes_back() {
    for code in [A, "projects/p/crates/a/src/snapshots/frozen"] {
        let world = World::new();
        world.hand_in_all("First", &[(PAINTING, Some("1\n")), (code, Some("1\n"))]);
        world.hand_in_all("Second", &[(PAINTING, Some("2\n")), (code, Some("2\n"))]);
        let said = world.ok("orchestrator", &["run"]);
        assert!(said.contains("Sent task 2 back"), "{said}");
        let again = world.ok("ada", &["next"]);
        assert!(again.contains(&format!("conflicts in {code}.")), "{again}");
    }
}
