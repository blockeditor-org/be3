use super::*;
use be_block_content::Misread;

/// `FolderEntry` whose name for the block is damaged.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct RenamedEntry {
    block: Named,
}

#[derive(Clone, Debug, Default, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
struct Named {
    by: BlockRef,
    title: String,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct RenamedListing {
    entries: List<RenamedEntry>,
}

impl Root for RenamedListing {
    const CONTENT_TYPE: Uuid = Folder::CONTENT_TYPE;
}

/// What is damaged is lost already, so one that names a block goes with it when that leaves: the
/// folder would list it for good, and seem not to.
#[test]
fn a_child_only_something_damaged_names_leaves_and_takes_that_with_it() {
    let (old, new) = (Uuid::from_u128(0x01d), Uuid::from_u128(0x2e3));
    let mut renamed = Document::new(&RenamedListing::default());
    let entry = RenamedEntry {
        block: Named {
            by: BlockRef(old),
            title: "One".to_owned(),
        },
    };
    let (_, listing) = RenamedListing::ENTRIES.insert(ObjectId::ROOT, Anchor::End, &entry);
    renamed.apply(&listing.into());

    let mut sim = Sim::<FolderContent>::new(1, folder_module);
    sim.open(0);
    let misread = |sim: &Sim<FolderContent>| sim.devices[0].status.misread;
    let held = renamed.encode();
    assert!(sim.change(
        0,
        Change::Replace {
            bytes: held.clone(),
            restores: false
        }
    ));
    assert_eq!(misread(&sim), Some(Misread::Damaged));
    // One that takes its place would be listed nowhere.
    let replace = Change::Child(ChildChange::Replace { old, new });
    assert_eq!(sim.changed(0, replace), Changed::Locked(Misread::Damaged));
    assert_eq!(sim.content(0).encode(), held);

    let delete = Change::Child(ChildChange::Delete(old));
    assert_eq!(sim.changed(0, delete), Changed::Made);
    assert!(!sim.content(0).block_refs().contains(&old));
    assert_eq!(misread(&sim), None);
}
