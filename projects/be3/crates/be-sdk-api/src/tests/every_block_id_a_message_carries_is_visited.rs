use crate::{AccessLevel, BlockIdRole, BlockInfo, BlockLocation, VersionCommand};

#[test]
fn every_block_id_a_message_carries_is_visited() {
    let mut info = BlockInfo {
        block_id: [1; 16],
        block_type: [9; 16],
        author: Some([9; 16]),
        parent: Some(BlockLocation::Block([1; 16])),
        references: vec![[1; 16]],
        access: AccessLevel::Edit,
        metadata: crate::BlockMetadata::default(),
        locked: false,
        deleted: false,
        sets_access: false,
        size: 0,
        tree_size: 0,
        out_of_reach: false,
        unread: 0,
    };
    let mut listing = crate::AccessListing {
        grants: vec![crate::AccessGrant {
            account: [9; 16],
            email: String::new(),
            display_name: String::new(),
            administrator: false,
            author: false,
            granted: None,
            inherited: AccessLevel::None,
            effective: AccessLevel::Edit,
            source: Some([1; 16]),
            waiting: false,
            through_link: false,
            guest: false,
        }],
        company: false,
        set_inside: 0,
        levels: Vec::new(),
        host: None,
        offered: None,
    };
    let mut command = VersionCommand::Adopt { block_id: [1; 16] };
    let mut said = crate::EditorState {
        focus: Some(crate::Focus {
            block_id: Some([1; 16]),
            block_type: [9; 16],
            editor: Some([9; 16]),
            via: vec![[1; 16]],
        }),
        ..crate::EditorState::default()
    };
    let mut visit = |role, block_id: &mut [u8; 16]| {
        assert_eq!(role, BlockIdRole::Existing);
        *block_id = [5; 16];
    };
    info.visit_block_ids(&mut visit);
    command.visit_block_ids(&mut visit);
    listing.visit_block_ids(&mut visit);
    said.visit_block_ids(&mut |block_id| *block_id = [5; 16]);
    for visited in [
        format!("{info:?}"),
        format!("{command:?}"),
        format!("{listing:?}"),
        format!("{said:?}"),
    ] {
        assert!(!visited.contains("[1, 1, 1"), "{visited}");
    }
}
