use be_sdk_beui::be_sdk_ui::BlockTypes;
use be_sdk_beui::block_menu::MenuBlock;
use be_sdk_beui::{BlockInfo, BlockParent};
use uuid::Uuid;

use super::workspace::Workspace;

pub fn unlink_permission(
    workspace: &Workspace,
    container: Option<Uuid>,
) -> Result<(), &'static str> {
    let container_type = container.and_then(|container| workspace.known_type(container));
    let types = workspace.types();
    match (container, container_type) {
        (Some(_), Some(block_type)) if !types.child_operations(block_type).replace => {
            Err("This container doesn't support replacing a reference")
        }
        (Some(container), Some(_)) if !workspace.can_edit(container) => {
            Err("You don't have permission to edit this container")
        }
        (Some(_), Some(_)) => Ok(()),
        _ => Err("Loading…"),
    }
}

fn can_delete_from(workspace: &Workspace, source: BlockParent) -> bool {
    match source {
        BlockParent::Root | BlockParent::Unfiled => true,
        BlockParent::Detached => false,
        BlockParent::Block(id) => {
            let types = workspace.types();
            workspace
                .known_type(id)
                .is_some_and(|block_type| types.child_operations(block_type).delete)
                && workspace.can_edit(id)
        }
    }
}

/// `block` as a menu acts on it, opened from `containing`, or from where it lives with none.
pub fn menu_block(workspace: &Workspace, block: &BlockInfo, containing: Option<Uuid>) -> MenuBlock {
    let is_reference = containing.is_some_and(|id| block.parent != Some(BlockParent::Block(id)));
    let source = containing.map(BlockParent::Block).or(block.parent);
    let source = source.unwrap_or(BlockParent::Detached);
    MenuBlock {
        id: block.id,
        block_type: block.block_type,
        name: workspace.label(block.id, block.block_type).name,
        source,
        is_reference,
        access: block.access,
        can_edit: workspace.can_edit(block.id),
        can_delete: can_delete_from(workspace, source),
    }
}
