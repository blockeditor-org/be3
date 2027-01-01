use be_block_graph::{Access, BlockParent};
use be_block_protocol::{BlockSummary, ErrorCode};
use uuid::Uuid;

use super::*;

/// What waits unsent since access was lost has the whole time to be kept again when access comes
/// back and is lost again, with what was made in it, and when more of it is set aside: neither
/// goes by when the first of it was. What the server refused waits by when the block could last
/// be read.
#[test]
fn what_waits_unsent_starts_its_time_again_as_access_is_lost_again() {
    let path = std::env::temp_dir().join(format!("be-client-refs-{}.sqlite3", Uuid::new_v4()));
    let scope = Scope {
        server: "server".to_owned(),
        account: Uuid::new_v4(),
        organization: Uuid::new_v4(),
    };
    let refs = RefsDb::open(&path).unwrap().scope(scope).unwrap();
    let [folder, note] = [Uuid::new_v4(), Uuid::new_v4()];
    let mut changed = 0;
    let mut note_as = |block, parent, access| {
        changed += 1;
        refs.note(&[BlockSummary {
            id: block,
            content_type: Uuid::from_u128(0x11_11),
            access,
            author: None,
            parent: Some(parent),
            head: None,
            metadata: Vec::new(),
            version: None,
            key: None,
            scope: None,
            changed,
            entry: None,
            held: false,
            unplaced: None,
            opens_inside: false,
            sets_access: false,
            size: 0,
            tree_size: 0,
            owner_only: false,
        }])
        .unwrap();
    };
    let define = |block| {
        refs.push(Op::Define(Defining {
            block,
            metadata: vec![1],
            references: Vec::new(),
            from: None,
        }))
        .unwrap();
    };
    note_as(folder, BlockParent::Root, Access::View);
    note_as(note, BlockParent::Block(folder), Access::Manage);
    define(folder);
    refs.push(Op::Create(Creation {
        block: note,
        content_type: Uuid::from_u128(0x11_11),
        parent: BlockParent::Block(folder),
        metadata: Vec::new(),
        references: Vec::new(),
        key: Uuid::new_v4(),
        keys: KeySet::default(),
        owner_only: false,
        root: Vec::new(),
        placement: Vec::new(),
        unchecked: false,
    }))
    .unwrap();
    for block in [folder, note] {
        assert!(refs.move_to_unsent(block, 1, None).unwrap());
    }
    let since = |block| {
        let unsent = refs.unsent().into_iter().find(|(held, _)| *held == block);
        unsent.unwrap().1.since
    };

    note_as(folder, BlockParent::Root, Access::Edit);
    assert_eq!([folder, note].map(since), [1, 1], "nothing is lost");
    note_as(folder, BlockParent::Root, Access::View);
    assert!(since(folder) > 1);
    assert!(since(note) > 1);

    define(folder);
    let why = Aside::Refused(ErrorCode::ObjectTooLarge);
    assert!(refs.move_to_unsent(folder, 2, Some(why)).unwrap());
    assert_eq!(since(folder), 2, "more of it was set aside");
    note_as(folder, BlockParent::Root, Access::Edit);
    note_as(folder, BlockParent::Root, Access::View);
    assert_eq!(since(folder), 2, "it was refused, and may be read");
    note_as(folder, BlockParent::Root, Access::None);
    assert!(since(folder) > 2);
}
