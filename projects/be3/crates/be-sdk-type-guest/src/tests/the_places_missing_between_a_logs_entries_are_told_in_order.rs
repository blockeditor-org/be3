use super::*;

/// A device away more than once has a gap for each time, and a place a repeat takes is not missing.
#[test]
fn the_places_missing_between_a_logs_entries_are_told_in_order() {
    use crate::editor::HeldLog;
    use be_block_content::{LogItem, Signer};
    let mut log = HeldLog::default();
    let take = |log: &mut HeldLog, seq: u64, id: u64| {
        log.take(LogItem {
            seq,
            id: Uuid::from_u128(id.into()),
            author: Uuid::from_u128(1),
            arrival: 1_000,
            payload: None,
            signer: Signer::Verified,
            imported: None,
        });
    };
    for seq in [3, 4, 9, 20] {
        take(&mut log, seq, seq);
    }
    // Entries heard before, again at later places.
    take(&mut log, 5, 3);
    take(&mut log, 12, 4);
    take(&mut log, 19, 9);
    assert_eq!(log.gaps(), [6..9, 10..19]);
    for seq in [6, 7, 8] {
        take(&mut log, seq, seq);
    }
    assert_eq!(log.gaps(), [10..19]);
}
