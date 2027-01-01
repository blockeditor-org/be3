use crate::{AccessLevel, BlockIdRole, BlockInfo, BlockParent, VersionCommand};
use uuid::Uuid;

#[test]
fn every_block_id_a_message_carries_is_visited() {
    let mut info = BlockInfo {
        block_id: Uuid::from_bytes([1; 16]),
        block_type: Uuid::from_bytes([9; 16]),
        author: Some(Uuid::from_bytes([9; 16])),
        parent: Some(BlockParent::Block(Uuid::from_bytes([1; 16]))),
        references: vec![Uuid::from_bytes([1; 16])],
        access: AccessLevel::Edit,
        edits_refused: false,
        metadata: crate::BlockMetadata::default(),
        locked: false,
        deleted: false,
        sets_access: false,
        out_of_reach: false,
        unreadable: None,
        unread: 0,
    };
    let mut listing = crate::AccessListing {
        grants: vec![crate::AccessGrant {
            account: Uuid::from_bytes([9; 16]),
            email: String::new(),
            display_name: String::new(),
            administrator: false,
            author: false,
            granted: None,
            inherited: AccessLevel::None,
            effective: AccessLevel::Edit,
            source: Some(Uuid::from_bytes([1; 16])),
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
    let mut command = VersionCommand::Adopt {
        block_id: Uuid::from_bytes([1; 16]),
    };
    let mut said = crate::EditorState {
        focus: Some(crate::Focus {
            block_id: Some(Uuid::from_bytes([1; 16])),
            block_type: Uuid::from_bytes([9; 16]),
            via: vec![Uuid::from_bytes([1; 16])],
        }),
        ..crate::EditorState::default()
    };
    let mut found = crate::SearchResults {
        names: vec![crate::NamedBlock {
            block_id: Uuid::from_bytes([1; 16]),
            block_type: Uuid::from_bytes([9; 16]),
            name: String::new(),
            parent: Some(BlockParent::Block(Uuid::from_bytes([1; 16]))),
            folders: Vec::new(),
            can_edit: true,
        }],
        ..crate::SearchResults::default()
    };
    let mut visit = |role, block_id: &mut Uuid| {
        assert_eq!(role, BlockIdRole::Existing);
        *block_id = Uuid::from_bytes([5; 16]);
    };
    info.visit_block_ids(&mut visit);
    command.visit_block_ids(&mut visit);
    listing.visit_block_ids(&mut visit);
    found.visit_block_ids(&mut visit);
    said.visit_block_ids(&mut |block_id| *block_id = Uuid::from_bytes([5; 16]));
    for visited in [
        format!("{info:?}"),
        format!("{command:?}"),
        format!("{listing:?}"),
        format!("{found:?}"),
        format!("{said:?}"),
    ] {
        assert!(!visited.contains("[1, 1, 1"), "{visited}");
    }
}
