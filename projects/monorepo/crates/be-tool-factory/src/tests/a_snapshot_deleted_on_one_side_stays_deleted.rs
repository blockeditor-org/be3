use super::*;

#[test]
fn a_snapshot_deleted_on_one_side_stays_deleted() {
    let deleted = [(PAINTING, None), (A, Some("a2\n"))];
    let changed = [(PAINTING, Some("changed\n")), (B, Some("b2\n"))];
    for [first, second] in [[deleted, changed], [changed, deleted]] {
        let world = World::new();
        world.hand_in_all("First", &first);
        world.hand_in_all("Second", &second);
        world.ok("orchestrator", &["run"]);
        assert_eq!(world.state().batch.unwrap().tasks, [1, 2]);
        world.passes();
        world.ok("orchestrator", &["run"]);
        assert_eq!(world.on_main(A), "a2");
        assert_eq!(world.on_main(B), "b2");
        let painting = format!("origin/main:{PAINTING}");
        let git = world.git("orchestrator");
        assert!(!git.succeeds(&["cat-file", "-e", &painting]));
    }
}
