use super::*;

#[test]
fn a_batch_lands_as_ci_verified_it() {
    let world = World::new();
    world.hand_in("Change a", A, "a2\n");
    world.hand_in("Change b", B, "b2\n");
    let said = world.ok("orchestrator", &["run"]);
    assert!(said.contains("Batch 1"), "{said}");
    assert!(
        world.github.pulls.borrow()[1]
            .1
            .starts_with("<!-- factory-inbox: 1 -->\n")
    );
    let waiting = world.ok("orchestrator", &["run"]);
    assert!(waiting.contains("CI is verifying"), "{waiting}");
    assert_eq!(world.on_main(A), "a");

    let tip = world.batch_tip();
    world.passes();
    let landed = world.ok("orchestrator", &["run"]);
    assert!(landed.contains("1: Change a\n    done\n"), "{landed}");
    assert_eq!(world.git("orchestrator").needed_tip("main").unwrap(), tip);
    assert_eq!(world.on_main(B), "b2");
    assert!(world.state().tasks.is_empty());
}
