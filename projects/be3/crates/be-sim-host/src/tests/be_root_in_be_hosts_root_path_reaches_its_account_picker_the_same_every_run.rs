use super::*;

/// be-root, in be-host's root path in process on a fresh data directory: one `settle` brings it
/// to its account picker, with the clock stopped, since its clock and its instances' are the
/// host's frame clock and a compile is waited for rather than raced; and it shows the same tree
/// whether its rounds run their steps one at a time or all at once.
#[test]
fn be_root_in_be_hosts_root_path_reaches_its_account_picker_the_same_every_run() {
    let picker = |run| {
        let mut running = in_host(be_host::BE_ROOT, run);
        let host = &mut running.host;
        host.drive(&["settle"]);
        let tree = host.drive(&["tree"]);
        assert!(
            tree.contains("Button \"Add account\""),
            "one settle brings be-root to its account picker:\n{tree}"
        );
        tree
    };
    let expected = picker(Run::OneAtATime);
    for _ in 0..2 {
        assert_eq!(
            picker(Run::Parallel),
            expected,
            "in parallel, the same tree"
        );
    }
}
