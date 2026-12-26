use std::collections::HashSet;

use uuid::Uuid;

use crate::search::{LOOKED_AT, Searching};

#[test]
fn blocks_that_stay_queued_for_search_hold_up_none_behind_them() {
    let blocks: Vec<Uuid> = (1..=3 * LOOKED_AT as u128).map(Uuid::from_u128).collect();
    let mut search = Searching::default();
    for block in &blocks {
        search.sealed(*block);
    }
    let mut seen = HashSet::new();
    for _ in 0..3 {
        let looked = search.look();
        for block in &looked {
            // Not ready to be written: queued again.
            search.sealed(*block);
        }
        seen.extend(looked);
    }
    assert_eq!(seen.len(), blocks.len());
}
