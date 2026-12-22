use super::*;

/// The replica's reload of an offline merge never reaches this device's order: its journal is on
/// the commit under the merge, and still holds the edit the merge holds. Opened again there, the
/// replica finds what the merge went over in its history, a stash marked as a seal is, and
/// merges it in from there (`journal_for`).
#[test]
fn an_offline_merge_whose_reload_was_lost_in_a_crash_counts_each_edit_once() {
    crashed_after_an_offline_merge(crate::replicas::HeldCall::Submit);
}
