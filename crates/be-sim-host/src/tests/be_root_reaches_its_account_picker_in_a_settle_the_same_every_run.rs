use super::*;

/// be-root, the root be-host runs, starts in the test host with the stack's instance it spawns:
/// one `settle` brings it to its account picker, with the clock stopped, since its own clock and
/// its instances' are the host's frame clock and a compile is waited for rather than raced; and
/// it shows the same tree whether its rounds run their steps one at a time or all at once.
#[test]
fn be_root_reaches_its_account_picker_in_a_settle_the_same_every_run() {
    let picker = |run| {
        let mut host = SimHost::root(
            "be3.root",
            Setup {
                run,
                ..Setup::default()
            },
        )
        .expect("be-root starts");
        host.settle().expect("be-root settles");
        let tree = host.tree();
        assert!(
            tree.contains("Button \"Add account\""),
            "one settle brings be-root to its account picker:\n{tree}"
        );
        (tree, host.now())
    };
    let expected = picker(Run::OneAtATime);
    assert_eq!(expected.1, FRAME, "the clock did not move");
    for _ in 0..3 {
        assert_eq!(picker(Run::Parallel), expected, "in parallel, the same");
    }
}
