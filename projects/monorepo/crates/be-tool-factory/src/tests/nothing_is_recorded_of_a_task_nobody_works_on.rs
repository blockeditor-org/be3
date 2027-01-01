use super::*;

#[test]
fn nothing_is_recorded_of_a_task_nobody_works_on() {
    let world = World::new();
    let id = world.hand_in("Change a", A, "a2\n").to_string();
    let refused = world.command("ada", &["review", &id, "fail", "no"]);
    let refused = refused.unwrap_err();
    assert!(refused.contains("./scripts/factory return"), "{refused}");
    world.ok("orchestrator", &["return", &id, "not so"]);
    let before = world.state();
    let refused = world.command("ada", &["review", &id, "pass"]).unwrap_err();
    assert!(refused.contains("nothing was recorded"), "{refused}");
    assert!(refused.contains("./scripts/factory next"), "{refused}");
    assert_eq!(world.state(), before);
    world.ok("ada", &["next"]);
    world.ok("ada", &["review", &id, "pass"]);
}
