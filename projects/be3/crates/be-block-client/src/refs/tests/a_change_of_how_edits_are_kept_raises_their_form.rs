use super::*;

/// A build tells the edits a newer one kept, which stay for it, from those an older one did, by the
/// number of their form alone. Where this fails, raise `EDITS_FORM` by one and write down the types
/// as they are now.
#[test]
fn a_change_of_how_edits_are_kept_raises_their_form() {
    let types = [
        kept_ops::types_of::<JournalHead>(),
        kept_ops::types_of::<JournalEntry>(),
        kept_ops::types_of::<OpenEdits>(),
        kept_ops::types_of::<KeptEdit>(),
        kept_ops::types_of::<KeptCarried>(),
        kept_ops::types_of::<SetAside>(),
    ];
    let types: Vec<u8> = (types.iter()).flat_map(|types| *types.as_bytes()).collect();
    assert_eq!(
        (EDITS_FORM, Hash::of(&types).to_string().as_str()),
        (
            1,
            "4029d7c176f2d3b2fdf4e86d20d7c7bf108c237d4a1f3aac46ff0c14dabd13e1"
        )
    );
}
