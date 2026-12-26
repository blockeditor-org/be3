use super::*;

/// This device numbers an edit offline, stops as in a crash before sealing it, and then writes
/// the block with no replica open. Its journal, the edit's only copy, is on the commit under that
/// head: a replica opens on the journal there and merges the head in. Passed over, the edit was
/// not shown, and the next one, numbered after it, was never taken.
#[test]
fn a_head_written_with_no_replica_open_is_merged_into_what_this_device_numbered() {
    written_with_no_replica_open_after_a_crash(false);
}
