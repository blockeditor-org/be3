use super::*;
use be_block_content::Misread;

/// `FolderEntry` as a newer build writes it: with something more that must be understood.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerEntry {
    block: BlockRef,
    #[schema(critical)]
    pinned: bool,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerListing {
    entries: List<NewerEntry>,
}

impl Root for NewerListing {
    const CONTENT_TYPE: Uuid = Folder::CONTENT_TYPE;
}

/// A block a folder lists twice, once in an entry a newer build changed, is not taken out of the
/// other alone.
#[test]
fn a_child_change_some_of_which_is_locked_is_refused_whole() {
    let (old, new) = (Uuid::from_u128(0x01d), Uuid::from_u128(0x2e3));
    let mut twice = Document::new(&NewerListing::default());
    for pinned in [false, true] {
        let entry = NewerEntry {
            block: BlockRef(old),
            pinned,
        };
        let (_, listing) = NewerListing::ENTRIES.insert(ObjectId::ROOT, Anchor::End, &entry);
        twice.apply(&listing.into());
    }
    let mut sim = Sim::<FolderContent>::new(1, folder_module);
    sim.open(0);
    let held = twice.encode();
    assert!(sim.change(
        0,
        Change::Replace {
            bytes: held.clone(),
            restores: false
        }
    ));
    let replace = Change::Child(ChildChange::Replace { old, new });
    assert_eq!(sim.changed(0, replace), Changed::Locked(Misread::Newer));
    assert_eq!(sim.content(0).encode(), held);

    // An entry it reads whole goes, and one it doesn't goes with the row that is removed.
    let misread = |sim: &Sim<FolderContent>| sim.devices[0].status.misread;
    assert_eq!(misread(&sim), Some(Misread::Newer));
    assert_eq!(
        sim.changed(0, Change::Child(ChildChange::Delete(old))),
        Changed::Made
    );
    assert!(sim.content(0).block_refs().is_empty());
    assert_eq!(misread(&sim), None, "all that is left of it reads");
}
