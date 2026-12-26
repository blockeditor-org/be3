use super::*;

/// What drive's commands give be-host's root path in process: the tree once a person added an
/// account on this device and opened its workspace, its stack in step; the window's painting;
/// and the steps the rounds ran.
fn driven(run: Run) -> (String, beui::native::painting::Painting, Vec<Stepped>) {
    let mut running = in_host(run);
    let host = &mut running.host;
    host.drive(&["settle"]);
    host.drive(&["click", "Button \"Add account\""]);
    host.drive(&["click", "#account.local"]);
    host.drive(&["click", "#account.name"]);
    host.drive(&["type", "Ada"]);
    host.drive(&["key", "Enter"]);
    // The organization the account has.
    host.drive(&["click", "Button \"Personal\""]);
    opened(&mut running);
    let host = &mut running.host;
    let tree = host.drive(&["tree"]);
    let painting = host.painting();
    (tree, painting, running.seams.trace())
}

/// be-host's own root path (`RootShell`) runs in process under `sim`: drive's `settle`, `click`,
/// `type`, `key`, `wait`, `synced`, `tree` and `paint` reach it through beui-layer-drive as they
/// reach its window, and it gives the same tree, painting and trace whether its rounds run their
/// steps one at a time or all at once.
#[test]
fn be_hosts_root_path_adds_an_account_by_target_alike_one_at_a_time_and_in_parallel() {
    let expected = driven(Run::OneAtATime);
    let parallel = driven(Run::Parallel);
    assert_eq!(parallel.0, expected.0, "in parallel, the same tree");
    assert!(parallel.1 == expected.1, "in parallel, the same painting");
    assert_eq!(parallel.2, expected.2, "in parallel, the same trace");
}
