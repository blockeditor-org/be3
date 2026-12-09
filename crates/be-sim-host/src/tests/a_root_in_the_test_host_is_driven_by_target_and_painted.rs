use super::*;

/// What a run of drive's commands as calls gives: the tree once the stack's instance shows its
/// account, and the window's painting.
fn driven(run: Run) -> (String, beui_paint_format::Painting) {
    let mut host = SimHost::root(
        ROOT,
        Setup {
            run,
            ..Setup::default()
        },
    )
    .expect("the root starts");
    host.settle().expect("the root settles");
    assert!(host.tree().starts_with("Window at 0,0 size 1024x768"));
    let starts = STARTS_STACK.name().expect("the key has a name");
    host.key(&starts).expect("the root takes input");
    // The root lists what it said in its tree, which drive's `wait` reads.
    let shown = format!("{CORE_SHOWS}{STACK_ACCOUNT}");
    host.wait(&shown)
        .expect("the root lists the account the stack shows");
    host.wait(SESSION_SHOWN)
        .expect("the root lists the session the stack shows");
    // A press on the triangle's screen, by a point in the window, as the native host test
    // presses it: the root's labels have no place of their own.
    let (left, top) = be_sdk_root_testing::ORIGIN;
    let inside = format!("{},{}", left + 10.0, top + 10.0);
    let place = host.place(&inside).expect("a point has a place");
    assert_eq!((place.min.x, place.min.y), (left + 10.0, top + 10.0));
    host.click(&inside)
        .expect("a press lands where the target is");
    host.synced().expect("the stack's instance comes in step");
    let tree = host.tree();
    let painted = host.paint().expect("the window paints");
    host.offline(true).expect("the server goes away");
    host.offline(false).expect("the server comes back");
    assert!(host.frames() > 0, "frames were drawn");
    (tree, painted)
}

/// The test host answers drive's commands as calls: input by key and by a target the tree
/// names, `wait`, `settle`, `synced`, `offline`, `frames`, and `paint`, which composes the root's
/// surfaces as be-host does (beui-root-painting). The tree and the painting are the same whether
/// a round runs its steps one at a time or all at once.
#[test]
fn a_root_in_the_test_host_is_driven_by_target_and_painted() {
    let expected = driven(Run::OneAtATime);
    assert!(
        !expected.1.frame.primitives.is_empty(),
        "the root's surfaces paint"
    );
    assert_eq!(
        driven(Run::Parallel),
        expected,
        "in parallel, the same tree and painting"
    );
}
