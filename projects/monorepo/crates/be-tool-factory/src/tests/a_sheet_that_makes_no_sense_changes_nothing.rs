use super::*;

#[test]
fn a_sheet_that_makes_no_sense_changes_nothing() {
    let world = World::new();
    world.add("=== a: One\n\n=== b: Two\nafter: a\n");
    let before = world.state();
    let revision = sheet::revision(&world.ok("orchestrator", &["tasks"]))
        .unwrap()
        .to_owned();
    for (wrong, why) in [
        ("=== 2: Two\nafter: 1\n", "which is dropped"),
        (
            "=== 1: One\nafter: 2\n\n=== 2: Two\nafter: 1\n",
            "after itself",
        ),
        ("=== 9: Nine\n", "no task of the sheet"),
        ("=== 1: One\nbuilder: bob\n\n=== 2: Two\n", "no builder"),
        ("=== 1: One\ncolour: red\n\n=== 2: Two\n", "no field"),
    ] {
        let sheet = world.sheet(&format!("# revision: {revision}\n{wrong}"));
        let error = world
            .command("orchestrator", &["tasks", "apply", &sheet])
            .unwrap_err();
        assert!(error.contains(why), "{error}");
    }
    assert_eq!(world.state(), before);
}
