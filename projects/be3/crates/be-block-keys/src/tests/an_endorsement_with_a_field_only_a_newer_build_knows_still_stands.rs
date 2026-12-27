use super::*;

/// A newer build's keys may hold more than this one knows, in the statement that endorses them
/// too: the statement is checked as it was signed, so the log still checks. One with a field that
/// must be understood stops it, as an entry's does, and is not forged.
#[test]
fn an_endorsement_with_a_field_only_a_newer_build_knows_still_stands() {
    #[derive(be_wasm_schema::Schema)]
    #[schema(unfrozen)]
    struct NewerIdentity {
        public: RecoveryPublic,
        signing: SigningPublic,
        also: Option<u64>,
        #[schema(critical)]
        only: Option<u64>,
    }
    /// `Statement`, whose kinds before `Retires` are unused here.
    #[allow(dead_code)]
    #[derive(be_wasm_schema::Schema)]
    #[schema(unfrozen, closed)]
    enum NewerStatement {
        Access,
        Name,
        Escrow,
        LogEntry,
        LogHead,
        Retires {
            log: LogId,
            account: [u8; 16],
            new: NewerIdentity,
        },
    }

    let (old, new) = (
        RecoveryPhrase::generate().secret(),
        RecoveryPhrase::generate().secret(),
    );
    let (log, ada) = (log_of([7; 16]), [1; 16]);
    let root = Entry::root(&old, ada, log);
    let checked = |also, only| {
        let bytes = be_wasm_schema::encode(&NewerStatement::Retires {
            log,
            account: ada,
            new: NewerIdentity {
                public: new.public(),
                signing: new.signing(),
                also,
                only,
            },
        })
        .unwrap();
        let endorsement = SignedBytes {
            signature: sign_with(&old.signing_key(), &bytes),
            bytes,
        };
        let retires = Record::Retirement(Retirement {
            account: ada,
            old: old.signing(),
            new: new.identity(),
            endorsement,
            administrator: false,
        });
        let entry = Entry::sign(&new, ada, log, Some(root.hash()), false, retires);
        let steps = [root.clone(), entry].map(Step::Entry);
        check_log(log, root.hash(), &steps, &|_| None)
    };
    for also in [None, Some(5)] {
        let checked = checked(also, None).unwrap();
        assert_eq!(checked.signers.get(&ada), Some(&new.signing()));
    }
    assert_eq!(checked(None, Some(5)).err(), Some(KeyError::Newer));
}
