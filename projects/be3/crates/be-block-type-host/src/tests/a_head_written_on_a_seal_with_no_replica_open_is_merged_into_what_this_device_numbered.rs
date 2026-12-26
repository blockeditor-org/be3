use super::*;

/// As `a_head_written_with_no_replica_open_is_merged_into_what_this_device_numbered`,
/// but what the server ordered was sealed as the connection dropped, and the head goes on that
/// seal: this device's journal starts from it, with the offline edit alone.
#[test]
fn a_head_written_on_a_seal_with_no_replica_open_is_merged_into_what_this_device_numbered() {
    written_with_no_replica_open_after_a_crash(true);
}
