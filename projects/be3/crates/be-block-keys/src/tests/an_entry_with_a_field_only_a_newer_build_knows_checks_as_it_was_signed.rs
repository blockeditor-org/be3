use super::*;

/// An entry is checked and hashed over the bytes that were signed, never over what this build
/// makes of them, so one a newer build gave a field checks here, and hashes as it does there.
#[test]
fn an_entry_with_a_field_only_a_newer_build_knows_checks_as_it_was_signed() {
    #[derive(be_wasm_schema::Schema)]
    #[schema(unfrozen, grows)]
    struct NewerEntry {
        log: LogId,
        #[schema(with = Vec<u8>)]
        outline: AsWritten<Outline>,
        record: Record,
        below: Vec<Below>,
        signer: [u8; 16],
        note: String,
    }
    #[derive(be_wasm_schema::Schema)]
    #[schema(unfrozen, grows)]
    enum NewerStatement {
        Access(NewerEntry),
    }

    let owner = RecoveryPhrase::generate().secret();
    let log = log_of([7; 16]);
    let root = Entry::root(&owner, [1; 16], log);
    let known = Entry::sign(
        &owner,
        [1; 16],
        log,
        Some(root.hash()),
        false,
        Record::Opening(Opening {
            level: Level::View,
            authority: Authority::Log,
        }),
    );
    let says = AccessEntry::clone(&known);
    let bytes = be_wasm_schema::encode(&NewerStatement::Access(NewerEntry {
        log: says.log,
        outline: says.outline,
        record: says.record,
        below: says.below,
        signer: says.signer,
        note: "why".to_owned(),
    }))
    .unwrap();
    let signature = sign_with(&owner.signing_key(), &bytes);
    let sent = SignedBytes { bytes, signature }.encode();
    let entry = Entry::decode(&sent).unwrap();
    assert_eq!(entry.record, known.record);
    assert_ne!(entry.hash(), known.hash());
    assert_eq!(entry.encode(), sent, "it goes on as it came");
    let step = Step::Entry(entry.clone());
    assert_eq!(Step::decode(&step.encode()), Ok(step));
    let checked = check_log(log, root.hash(), &[root, entry], &|_| None).unwrap();
    assert_eq!(checked.open_inside, Level::View);
}
