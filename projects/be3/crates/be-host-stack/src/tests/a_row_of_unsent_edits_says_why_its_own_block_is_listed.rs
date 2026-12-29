use be_block_client::{Aside, Unsendable, UnsentBlock};
use be_block_graph::Access;

use super::*;

/// Discarding a row asks for what it says it is listed for, so it says that of its own block, and of
/// what goes with it only where that is listed alone: said of a note in it, nothing would go.
#[test]
fn a_row_of_unsent_edits_says_why_its_own_block_is_listed() {
    let folder = UnsentBlock {
        block: Uuid::from_u128(1),
        head: None,
        commits: Vec::new(),
        since: 0,
        access: Some(Access::View),
        refused: None,
        kept_edits: 0,
        entries: 0,
        name: None,
        made_in: None,
        belongs_to: None,
    };
    let quota = Aside::Refused(be_block_protocol::ErrorCode::OverQuota);
    let refused = Some(Unsendable::SetAside(quota));
    let note = UnsentBlock {
        block: Uuid::from_u128(2),
        refused,
        made_in: Some(folder.block),
        ..folder.clone()
    };
    let settings = UnsentBlock {
        block: Uuid::from_u128(3),
        refused,
        belongs_to: Some(folder.block),
        ..folder.clone()
    };
    let aside = |listed: &[UnsentBlock]| {
        let rows = crate::unsent_rows(listed, |_| None);
        assert_eq!(rows.len(), 1);
        (rows[0].aside, rows[0].refused.is_some())
    };
    for held in [&note, &settings] {
        assert_eq!(aside(&[held.clone(), folder.clone()]), (None, false));
        assert_eq!(aside(&[folder.clone(), held.clone()]), (None, false));
    }
    assert_eq!(aside(&[settings]), (refused, true));
}
