use be_sdk_beui::PickAnchor;

use super::*;

#[test]
fn value_picker_filter_is_exact() {
    let block_type = Uuid::new_v4();
    let filtered = value_block_filter(DatabaseBlockPickRequest {
        field_id: Uuid::new_v4(),
        block_type: Some(block_type),
        anchor: PickAnchor::Centre,
    });
    assert_eq!(filtered.block_types, vec![block_type]);

    let unrestricted = value_block_filter(DatabaseBlockPickRequest {
        field_id: Uuid::new_v4(),
        block_type: None,
        anchor: PickAnchor::Centre,
    });
    assert!(unrestricted.block_types.is_empty());
}
