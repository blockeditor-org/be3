use super::*;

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

/// A document whose root holds nothing but field 100, which holds nothing and must be understood.
const NEWER: [u8; 5] = [0x18, 3, 0x00, 0x91, 0x03];

/// A block a folder lists twice, once in an entry a newer build changed, is not taken out of the
/// other alone; and a folder that seems not to list it, as this build reads none of what a newer
/// one wrote at its root, does not answer that it let it go.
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
    for (held, change) in [
        (twice.encode(), ChildChange::Replace { old, new }),
        (NEWER.to_vec(), ChildChange::Delete(old)),
    ] {
        assert!(sim.change(0, Change::Replace(held.clone())));
        assert_eq!(sim.changed(0, Change::Child(change)), Changed::Locked);
        assert_eq!(sim.content(0).encode(), held);
    }
}
