use super::*;

/// The server rejects an open replica's seal for the head another device wrote, and the outbox's
/// drain merges the two before that is heard. The seal leaves the outbox, the merge holding it
/// still, so the replica counts its edit as sealed; then the server takes the merge no more than
/// the seal, refused for good or rejected for a newer head. The replica opens on the server's
/// head, and the edit its journal holds goes in the next seal, rather than be dropped as part of
/// a head the server went on from.
#[test]
fn a_seal_that_left_the_outbox_before_its_merge_was_taken_back_is_not_taken_for_sent() {
    rejected_as_its_merge_waits(MergeEnding::Refused);
    rejected_as_its_merge_waits(MergeEnding::Rejected);
}
