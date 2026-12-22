use super::*;

/// The reload of an offline merge is in this device's order, but the crash comes before the
/// journal starts from the merge. Passed over as resting on another commit, that journal left
/// the device numbering from it and the replica from the start, and no edit was taken again.
#[test]
fn an_offline_merge_whose_journal_was_not_trimmed_in_a_crash_counts_each_edit_once() {
    crashed_after_an_offline_merge(crate::replicas::HeldCall::RebaseJournal);
}
