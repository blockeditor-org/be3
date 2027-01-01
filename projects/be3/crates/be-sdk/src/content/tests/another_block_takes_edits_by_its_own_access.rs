use be_block_content::BlockContent;

use super::*;
use crate::{AccessLevel, BlockInfo, BlockParent, BlockQuery};

/// A view that may only be read, of a table that may be changed, and the other way round. A table
/// whose edits are refused until they are taken again may not be changed either.
#[test]
fn another_block_takes_edits_by_its_own_access() {
    let fixture = Fixture::new();
    let host = &fixture.host;
    let block = uuid::Uuid::from_u128(1);
    let other = LiveContent::<ChecklistContent>::new(host.clone(), Some(block), uuid::Uuid::nil());
    host.set_content_of(block, HostContent::of(&ChecklistContent::default()));
    other.pump();
    let taken = |own, access, edits_refused| {
        host.set_editable(own);
        let mut info = BlockInfo::new(block, ChecklistContent::CONTENT_TYPE, BlockParent::Root);
        info.access = access;
        info.edits_refused = edits_refused;
        host.set_blocks(BlockQuery::Block(block), vec![info]);
        other.operate(Checklist::add("one more").1);
        host.take_content_operations_of(block).len()
    };
    assert_eq!(taken(false, AccessLevel::Edit, false), 1);
    assert_eq!(taken(true, AccessLevel::View, false), 0);
    assert_eq!(taken(true, AccessLevel::Edit, true), 0);
}
