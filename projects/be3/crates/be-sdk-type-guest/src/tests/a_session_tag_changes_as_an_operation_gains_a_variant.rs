use be_block_content::{BlockContent, LiveEdit};
use be_wasm_schema::{Definition, Descriptor, Member, Shape};

use super::an_operation_adds_a_part_by_its_hash::Shelf;
use crate::wire::{session_tag, tag_of_formats};

/// The tag of a block type's sessions covers its operations: one more variant is another tag, so
/// a build without it never reads a journal that may hold it.
#[test]
fn a_session_tag_changes_as_an_operation_gains_a_variant() {
    let operations = Descriptor::of::<<Shelf as LiveEdit>::Op>();
    let tag = |operations: &Descriptor| {
        tag_of_formats(&Shelf::schema(), operations, &Shelf::session_schema())
    };
    assert_eq!(session_tag::<Shelf>(), tag(&operations));

    let mut grown = operations.clone();
    let variants = grown
        .definitions
        .values_mut()
        .find_map(|definition| match definition {
            Definition::Enum { variants, .. } => Some(variants),
            _ => None,
        })
        .expect("an operation is an enum");
    variants.push(Member::new(1_000, "Added", Shape::Unit));
    assert_ne!(tag(&grown), tag(&operations));
}
