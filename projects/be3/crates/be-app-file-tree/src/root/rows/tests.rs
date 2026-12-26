use be_sdk_beui::be_sdk_ui::{BlockCatalog, BlockTypeEntry};

use super::*;

mod access_marker_marks_limited_access;
mod deleting_needs_a_container_that_can_delete_children;
mod icon_overrides_keep_lock_and_deleted_markers;
mod reordering_needs_a_container_that_keeps_an_order;
mod unlinking_needs_a_container_that_can_replace_a_child;

const CONTAINER: Uuid = Uuid::from_u128(1);
const LISTED: Uuid = Uuid::from_u128(2);

/// The row of a block of the container, which lets `children` be done, or of none.
fn row_in(container: Option<Uuid>, children: ChildOperations) -> Row {
    let place = Outlined {
        container,
        ..Outlined::block(RowKey::Block(vec![LISTED]), 1, LISTED)
    };
    let parent = container.map_or(BlockParent::Root, BlockParent::Block);
    let holder = container.map(|_| Holder {
        children,
        can_edit: true,
    });
    let info = BlockInfo::new(LISTED, LISTED, parent);
    describe(&BlockCatalog::new([]), &place, &info, holder)
}
