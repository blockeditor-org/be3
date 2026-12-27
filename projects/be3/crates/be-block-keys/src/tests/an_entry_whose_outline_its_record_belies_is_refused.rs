use super::*;

/// The outline is all a reader of a proof path sees of an entry served it reduced, so one that
/// says other than its record does, its signer's own lie, is refused by whoever reads it whole.
#[test]
fn an_entry_whose_outline_its_record_belies_is_refused() {
    let owner = RecoveryPhrase::generate().secret();
    let log = log_of([7; 16]);
    let root = Entry::root(&owner, [1; 16], log);
    let opening = Record::Opening(Opening {
        level: Level::View,
        authority: Authority::Log,
    });
    let honest = Entry::sign(&owner, [1; 16], log, Some(root.hash()), false, opening);
    let check = |entry: Entry| {
        let pinned = root.hash();
        check_log(log, pinned, &[root.clone(), entry], &|_| None).map(|checked| checked.open_inside)
    };
    assert_eq!(check(honest.clone()), Ok(Level::View));
    let lies: [fn(&mut Outline); 6] = [
        |outline| outline.lowers = true,
        |outline| outline.places = true,
        |outline| outline.owns = true,
        |outline| outline.administers = true,
        |outline| outline.retires = true,
        |outline| outline.retires_administrator = true,
    ];
    for lie in lies {
        let mut says = AccessEntry::clone(&honest);
        let mut outline = *says.outline;
        lie(&mut outline);
        says.outline = AsWritten::new(outline);
        let signed = Statement::Access(says).sign_with(&owner.signing_key());
        let lying = Entry::decode(&signed.encode()).unwrap();
        assert!(lying.signed_by(&owner.signing()));
        assert_eq!(check(lying), Err(KeyError::Record), "{outline:?}");
    }
}
