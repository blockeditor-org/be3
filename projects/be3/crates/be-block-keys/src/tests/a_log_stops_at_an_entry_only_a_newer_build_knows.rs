use super::*;

/// A record of a kind a newer build added may be the one that removes somebody, so it is not
/// skipped: it does not read, and says that a newer build made it, not that it is forged.
#[test]
fn a_log_stops_at_an_entry_only_a_newer_build_knows() {
    /// `Record` and one more: the kinds this build knows are unused.
    #[allow(dead_code)]
    #[derive(be_wasm_schema::Schema)]
    #[schema(unfrozen, closed)]
    enum NewerRecord {
        A,
        B,
        C,
        D,
        E,
        F,
        G,
        H,
        I,
        J,
        K,
        L,
        M,
        N,
        O,
        P,
        Expels([u8; 16]),
    }
    #[derive(be_wasm_schema::Schema)]
    #[schema(unfrozen)]
    struct NewerEntry {
        log: LogId,
        #[schema(with = Vec<u8>)]
        outline: AsWritten<Outline>,
        record: NewerRecord,
        below: Vec<Below>,
        signer: [u8; 16],
        #[schema(critical)]
        until: Option<u64>,
    }
    #[derive(be_wasm_schema::Schema)]
    #[schema(unfrozen, closed)]
    enum NewerStatement {
        Access(NewerEntry),
    }

    let owner = RecoveryPhrase::generate().secret();
    let entry = |until| {
        let bytes = be_wasm_schema::encode(&NewerStatement::Access(NewerEntry {
            log: log_of([7; 16]),
            outline: AsWritten::new(*Entry::root(&owner, [1; 16], log_of([7; 16])).outline),
            record: NewerRecord::Expels([2; 16]),
            below: Vec::new(),
            signer: [1; 16],
            until,
        }))
        .unwrap();
        let signature = sign_with(&owner.signing_key(), &bytes);
        SignedBytes { bytes, signature }
    };
    for until in [None, Some(5)] {
        let sent = entry(until);
        assert_eq!(Entry::decode(&sent.encode()), Err(KeyError::Newer));
        #[derive(be_wasm_schema::Schema)]
        #[schema(unfrozen, closed)]
        enum Served {
            Entry(SignedBytes),
        }
        let step = be_wasm_schema::encode(&Served::Entry(sent)).unwrap();
        assert_eq!(Step::decode(&step), Err(KeyError::Newer));
    }
    let sent = entry(None).encode();
    let cut = &sent[..sent.len() - 1];
    assert_eq!(Entry::decode(cut), Err(KeyError::Record));
}
