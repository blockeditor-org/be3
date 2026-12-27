use super::*;

/// Two statements may hold the same fields: the variant tells them apart, so a signature over one
/// never verifies as another, nor as the same one of another organization or block.
#[test]
fn a_signature_over_one_statement_is_none_over_another() {
    let ada = RecoveryPhrase::generate().secret();
    let (identity, key) = (ada.identity(), ada.signing());
    let head = |organization: [u8; 16], block: [u8; 16]| Statement::LogHead {
        organization,
        block,
        size: 5,
        root: [3; 32],
    };
    let retires = |log: LogId| Statement::Retires {
        log,
        account: [2; 16],
        new: identity,
    };
    let statements = [
        head(ORGANIZATION, [1; 16]),
        head(ORGANIZATION, [9; 16]),
        head([9; 16], [1; 16]),
        Statement::LogEntry {
            organization: ORGANIZATION,
            block: [1; 16],
            id: [2; 16],
            said: [3; 32],
        },
        retires(log_of([1; 16])),
        retires(LogId::Organization([1; 16])),
        retires(LogId::Block {
            organization: [9; 16],
            block: [1; 16],
        }),
        Statement::Accepts {
            organization: ORGANIZATION,
            account: [2; 16],
            identity,
            key,
        },
        Statement::Opens {
            log: log_of([1; 16]),
            previous: None,
            grantee: [2; 16],
            identity,
            key,
            level: Level::View,
        },
    ];
    for (signed, statement) in statements.iter().enumerate() {
        let signature = ada.sign(statement);
        for (at, other) in statements.iter().enumerate() {
            assert_eq!(
                key.verifies(other, &signature),
                at == signed,
                "{statement:?} as {other:?}"
            );
        }
    }
}
