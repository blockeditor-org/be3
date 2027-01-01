use super::*;

/// The server rejects an open replica's seal, but takes the merge the outbox's drain made of it,
/// and so has the seal: the replica on it goes on from there to whatever head comes, though the
/// server thinned the merge away, and counts each edit once.
#[test]
fn a_rejected_seal_is_the_servers_once_it_takes_a_merge_that_holds_it() {
    rejected_as_its_merge_waits(MergeEnding::Taken);
}
