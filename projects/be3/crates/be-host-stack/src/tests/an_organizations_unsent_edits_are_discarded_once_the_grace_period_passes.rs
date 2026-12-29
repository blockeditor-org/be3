use std::time::Duration;

use be_block::{LostAccess, OfflineChoice};
use be_block_client::{Aside, Clock, Unsendable, UnsentBlock};
use be_block_graph::Access;

use super::super::worker::{Wall, expired_unsent};
use super::*;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

#[test]
fn an_organizations_unsent_edits_are_discarded_once_the_grace_period_passes() {
    let clock = Clock::manual();
    let wall = Wall::new(clock.clone());
    let block = Uuid::from_u128(1);
    let lost = UnsentBlock {
        block,
        head: None,
        commits: Vec::new(),
        since: wall.now(),
        access: Some(Access::None),
        refused: None,
        kept_edits: 0,
        entries: 0,
        name: None,
        made_in: None,
        unmade: false,
        belongs_to: None,
    };
    let refused = |block, access, why| UnsentBlock {
        block: Uuid::from_u128(block),
        access: Some(access),
        refused: Some(why),
        ..lost.clone()
    };
    let over_quota = Aside::Refused(be_block_protocol::ErrorCode::OverQuota);
    let over_quota = Unsendable::SetAside(over_quota);
    let unsent = [
        lost.clone(),
        refused(2, Access::Edit, over_quota),
        refused(3, Access::View, Unsendable::Entries),
        refused(4, Access::None, Unsendable::Entries),
        refused(7, Access::None, Unsendable::Damaged),
        UnsentBlock {
            block: Uuid::from_u128(5),
            access: Some(Access::Edit),
            ..lost.clone()
        },
        UnsentBlock {
            block: Uuid::from_u128(6),
            access: None,
            ..lost.clone()
        },
    ];
    let deleting = OfflineChoice {
        keep: true,
        fixed: true,
        on_lost_access: LostAccess::Delete,
        grace: 7 * DAY,
    };

    assert!(expired_unsent(&unsent, true, &deleting, wall.now()).is_empty());
    clock.advance(6 * DAY);
    assert!(
        expired_unsent(&unsent, true, &deleting, wall.now()).is_empty(),
        "unsent edits wait out the grace period"
    );
    clock.advance(DAY);
    assert_eq!(
        expired_unsent(&unsent, true, &deleting, wall.now()),
        vec![block, Uuid::from_u128(4)],
        "and go once it has passed, but not what the server refused of a block still read, nor what may be sent again, nor where access is not known"
    );
    assert!(
        expired_unsent(&unsent, false, &deleting, wall.now()).is_empty(),
        "a personal account never deletes them"
    );
    let keeping = OfflineChoice {
        on_lost_access: LostAccess::Keep,
        ..deleting
    };
    assert!(expired_unsent(&unsent, true, &keeping, wall.now()).is_empty());

    // A note made later in a folder that waits too: the folder waits for it.
    let folder = Uuid::from_u128(6);
    let made = |made_in, since| UnsentBlock {
        block: Uuid::from_u128(since as u128),
        since: wall.now() - since * DAY.as_millis() as i64,
        made_in,
        ..lost.clone()
    };
    let waiting = |note| {
        let unsent = [
            UnsentBlock {
                block: folder,
                ..made(None, 9)
            },
            made(Some(folder), 8),
            made(Some(folder), note),
        ];
        expired_unsent(&unsent, true, &deleting, wall.now()).len()
    };
    assert_eq!(waiting(1), 0);
    assert_eq!(waiting(7), 3);
}
