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
            "1ba6ce73d4e6f62f5dd3ed57c54b89d821be14fb7c6447e22c2a423c80b1fe92"
        )
    );
}
