use super::*;

/// A head merged into what another goes on from is held by it, and so by what goes on from that,
/// though the merge was made by a device whose own commits another lacks.
#[test]
fn a_head_merged_into_what_another_goes_on_from_is_told() {
    let store = store();
    let base = commit(&store, "base\n", 1_000, None);
    let kept = commit(&store, "kept\n", 2_000, Some(base));
    let on = commit(&store, "on\n", 2_000, Some(base));
    let beside = commit(&store, "beside\n", 2_500, Some(kept));
    let merge = merged(&store, &[base, beside]);
    let head = commit(&store, "more\n", 5_000, Some(merge));

    for (commit, told) in [(kept, true), (beside, true), (on, false)] {
        assert_eq!(store.merged_over(head, commit, on).unwrap(), told);
    }
    // Merged into what `on` does not go on from, it says nothing.
    let aside = merged(&store, &[beside, on]);
    assert!(!store.merged_over(aside, on, base).unwrap());
    assert!(!store.merged_over(beside, kept, on).unwrap());
}
