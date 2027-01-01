use super::*;
use be_block_content::{BlockMove, MoveStep, MovedBlock};

/// `Folder` as a newer build writes it: with something more that must be understood.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerFolder {
    entries: List<FolderEntry>,
    #[schema(critical)]
    sorted: bool,
}

impl Root for NewerFolder {
    const CONTENT_TYPE: Uuid = Folder::CONTENT_TYPE;
}

/// A folder a newer build wrote into takes no part of a move, open or closed: it says so rather
/// than that it did, on which the host would take the block out of where it was.
#[test]
fn a_child_change_to_a_folder_this_build_cannot_read_is_answered_as_locked() {
    let (listed, child) = (Uuid::from_u128(0x115), Uuid::from_u128(0xc41d));
    let mut newer = Document::new(&NewerFolder {
        sorted: true,
        ..NewerFolder::default()
    });
    let entry = FolderEntry {
        block: BlockRef(listed),
    };
    let (_, listing) = NewerFolder::ENTRIES.insert(ObjectId::ROOT, Anchor::End, &entry);
    newer.apply(&listing.into());
    let bytes = newer.encode();

    let mut sim = Sim::<FolderContent>::new(1, folder_module);
    sim.open(0);
    assert!(sim.change(
        0,
        Change::Replace {
            bytes: bytes.clone(),
            restores: false
        }
    ));
    assert!(sim.content(0).is_locked(ObjectId::ROOT));
    let moving = |step, into, block| Change::Move {
        of: BlockMove {
            id: Uuid::from_u128(0x30fe),
            blocks: vec![MovedBlock {
                block,
                parent: None,
            }],
            from: Some(Uuid::from_u128(0xf01e)),
            to: Some(Uuid::from_u128(0xf01d)),
        },
        step,
        into,
        made: None,
    };
    for change in [
        Change::Child(ChildChange::Add(child)),
        Change::Child(ChildChange::Delete(listed)),
        moving(MoveStep::Made, true, child),
        moving(MoveStep::Undone, false, listed),
    ] {
        assert_eq!(
            sim.changed(0, change),
            Changed::Locked(be_block_content::Misread::Newer)
        );
    }
    assert_eq!(sim.content(0).encode(), bytes);

    let closed = crate::child::<FolderContent>(Some(&bytes), ChildChange::Add(child), 1);
    assert!(closed.is_err_and(|why| why.contains("newer version")));
}
