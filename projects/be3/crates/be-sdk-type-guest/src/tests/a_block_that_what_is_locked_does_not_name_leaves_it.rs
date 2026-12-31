use super::*;

/// A document whose root holds nothing but field 100, which holds nothing and must be understood.
const NEWER: [u8; 5] = [0x18, 3, 0x00, 0x91, 0x03];

/// A block whose parent a newer build changed, but does not list, can be moved out of there: the
/// parent has nothing to let go of.
#[test]
fn a_block_that_what_is_locked_does_not_name_leaves_it() {
    let mut sim = Sim::<FolderContent>::new(1, folder_module);
    sim.open(0);
    assert!(sim.change(
        0,
        Change::Replace {
            bytes: NEWER.to_vec(),
            restores: false
        }
    ));
    let (block, other) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let leaves = Change::Child(ChildChange::Delete(block));
    assert_eq!(sim.changed(0, leaves), Changed::Made);
    let enters = Change::Child(ChildChange::Add(other));
    assert_eq!(
        sim.changed(0, enters),
        Changed::Locked(be_block_content::Misread::Newer)
    );
    assert_eq!(sim.content(0).encode(), NEWER);
}
