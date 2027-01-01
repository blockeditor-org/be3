use be_sdk_beui::BlockInfo;
use be_sdk_beui::be_sdk_ui::BlockTypes;
use be_sdk_beui::block_menu::MenuBlock;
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

/// `block` as a menu acts on it, opened from `containing`, or from where it lives with none.
pub fn menu_block(workspace: &Workspace, block: &BlockInfo, containing: Option<Uuid>) -> MenuBlock {
    let types = workspace.types();
    MenuBlock::of(types.as_ref(), block, containing, |id| workspace.info(id))
}
