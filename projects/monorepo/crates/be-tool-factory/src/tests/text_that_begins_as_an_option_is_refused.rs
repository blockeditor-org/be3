use super::*;

/// `submit --help` once handed a task in, with "--help" as its report.
#[test]
fn text_that_begins_as_an_option_is_refused() {
    let world = World::new();
    world.hand_in("One", A, "a2\n");
    world.add("=== b: Two\n");
    world.ok("ada", &["next"]);
    let before = world.state();
    for (who, arguments) in [
        ("ada", &["submit", "--help"][..]),
        ("ada", &["submit", " --help", "me"]),
        ("ada", &["review", "1", "pass", "--help"]),
        ("ada", &["review", "1", "fail", "--help"]),
        ("ada", &["join", "ada", "--help"]),
        ("orchestrator", &["return", "1", "--help"]),
    ] {
        let refused = world.command(who, arguments).unwrap_err();
        assert!(refused.contains(HELP), "{arguments:?}: {refused}");
    }
    assert_eq!(world.state(), before);
}
