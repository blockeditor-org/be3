use be_sdk_ui::BlockCatalog;
use beui::Badge;
use beui::icons::ICON_FLASK_CONICAL;
use uuid::Uuid;

/// What marks a block of `block_type`, and an offer to make one, while the type is early
/// (`BlockCatalog::early`): an update may no longer read its blocks.
pub fn early_badge(types: &BlockCatalog, block_type: Uuid) -> Option<Badge> {
    types.early(block_type).then(|| Badge {
        glyph: ICON_FLASK_CONICAL,
        label: "Early: blocks of this type may not survive an update".to_owned(),
    })
}
