use super::*;

#[test]
fn a_root_that_describes_a_tree_that_is_not_one_stops_be_host_with_it() {
    // The root's own update to its tree that AccessKit would reject stops the root, as any of
    // its failures does, and be-host exits saying why, rather than panicking in AccessKit.
    let mut host = HostTest::root(be_wasm_root_testing::ENTRY, Options::default());
    host.run(&["settle"]);
    host.key("F7");
    let log = host.stops();
    let said = "the root root_testing.wasm stopped: it described its window in an accessibility \
                tree that is not one: node 1 lists node 2 as a child twice";
    assert!(log.contains(said), "be-host says why it stopped:\n{log}");
    assert!(
        !log.contains("panicked"),
        "be-host stops without a panic:\n{log}"
    );
}
