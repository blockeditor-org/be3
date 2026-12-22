use super::*;

/// As `a_merge_whose_state_is_too_large_to_go_inline_goes_by_a_part`, the part's put failing
/// as the connection goes: the replica rejoins, on the journal the merge never trimmed, and
/// merges again, once.
#[test]
fn a_merge_whose_state_part_was_not_put_before_a_rejoin_counts_each_edit_once() {
    crate::replica::LARGEST_INLINE.with(|limit| limit.set(48));
    let mut sim = Sim::<ProseContent>::new(1, prose_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.type_at(0, 1, 0, "one\ntwo\nthree");
    sim.advance(crate::QUIET_INTERVAL);

    sim.type_at(0, 1, 0, "A");
    sim.type_at(0, 1, 2, "B");
    sim.settle();
    sim.fail_puts = usize::MAX;
    let elsewhere = sim.publish_elsewhere(&prose_of("one\ntwo\nTHREE"));
    sim.settle();
    assert_eq!(sim.head, Some(elsewhere), "no merge went without its state");
    sim.reopen(0);
    sim.settle();
    sim.fail_puts = 0;
    sim.advance(crate::replica::MERGE_RETRY_CEILING);
    sim.advance(crate::QUIET_INTERVAL);

    assert_eq!(prose(&sim.content(0)), "AoBne\ntwo\nTHREE");
    assert_eq!(prose(&sim.head_content()), "AoBne\ntwo\nTHREE");
    assert_eq!(sim.typed(0, 1), "AoBne\ntwo\nTHREE");
}
