use super::*;

/// What drive's commands give be-host's root path in process: the tree once the test root
/// spawned the stack's instance, added an account through it, took a press and came in step;
/// the window's painting; and the steps the rounds ran.
fn driven(run: Run) -> (String, beui::native::painting::Painting, Vec<Stepped>) {
    let mut running = in_host(ROOT, run);
    let host = &mut running.host;
    host.drive(&["settle"]);
    // F6: the root spawns the stack's instance, adds the account through it and opens its
    // organization, which it says in its tree.
    host.drive(&["key", "F6"]);
    host.drive(&["wait", &format!("{CORE_SHOWS}{STACK_ACCOUNT}")]);
    host.drive(&["wait", SESSION_SHOWN]);
    // A press on the triangle's screen, inside the root's surface.
    let (left, top) = be_sdk_root_testing::ORIGIN;
    host.drive(&["click", &format!("#root+{},{}", left + 10.0, top + 10.0)]);
    host.drive(&["synced"]);
    let tree = host.drive(&["tree"]);
    let painting = host.painting();
    (tree, painting, running.seams.trace())
}

/// be-host's own root path (`RootShell`) runs in process under `sim`: drive's `settle`, `key`,
/// `wait`, `click`, `synced`, `tree` and `paint` reach it through beui-layer-drive as they reach
/// its window, and it gives the same tree, painting and trace whether its rounds run their steps
/// one at a time or all at once.
#[test]
fn be_hosts_root_path_drives_the_test_root_by_target_alike_one_at_a_time_and_in_parallel() {
    let expected = driven(Run::OneAtATime);
    assert!(
        expected.0.contains(SESSION_SHOWN),
        "the tree shows the session:\n{}",
        expected.0
    );
    let parallel = driven(Run::Parallel);
    assert_eq!(parallel.0, expected.0, "in parallel, the same tree");
    assert!(parallel.1 == expected.1, "in parallel, the same painting");
    assert_eq!(parallel.2, expected.2, "in parallel, the same trace");
}
