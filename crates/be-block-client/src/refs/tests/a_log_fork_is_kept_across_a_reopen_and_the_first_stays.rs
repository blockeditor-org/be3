use uuid::Uuid;

use super::*;

/// The fork of a block's signed log a device found is its verdict for the block, kept in its
/// refs database across a restart; a fork found later, of another kind or against another
/// head, leaves the first in place, unless the first holds no log and the later one does.
#[test]
fn a_log_fork_is_kept_across_a_reopen_and_the_first_stays() {
    let path = std::env::temp_dir().join(format!("be-client-refs-{}.sqlite3", Uuid::new_v4()));
    let scope = Scope {
        server: "server".to_owned(),
        account: Uuid::new_v4(),
        organization: Uuid::new_v4(),
    };
    let block = Uuid::new_v4();
    let head = |size, byte| KeptLogHead {
        size,
        root: [byte; 32],
        frontier: None,
    };
    let first = LogFork {
        block,
        ours: head(3, 1),
        theirs: head(2, 2),
        prefix: Some([3; 32]),
        proof: vec![[6; 32]],
        from: HeadFrom::Session {
            account: scope.account,
            signature: vec![4; 64],
        },
        kind: ForkKind::Forked,
        found: Some(5),
        holds: true,
    };
    {
        let refs = RefsDb::open(&path).unwrap().scope(scope.clone()).unwrap();
        assert!(refs.found_fork(first.clone()).unwrap());
        let later = LogFork {
            from: HeadFrom::Server,
            kind: ForkKind::Misbehaved,
            ..first.clone()
        };
        assert!(!refs.found_fork(later).unwrap(), "the first fork stays");
    }

    let refs = RefsDb::open(&path).unwrap().scope(scope.clone()).unwrap();
    assert_eq!(
        refs.log_fork(block),
        Some(first.clone()),
        "the verdict outlives a restart"
    );
    assert_eq!(refs.log_fork(Uuid::new_v4()), None);
    assert!(
        !refs
            .found_fork(LogFork {
                theirs: head(2, 7),
                ..first.clone()
            })
            .unwrap(),
        "a verdict against another head leaves the first"
    );
    assert_eq!(refs.log_fork(block), Some(first.clone()));

    // A verdict that holds no log (another account's head) gives way to one that does.
    let other = Uuid::new_v4();
    let unproved = LogFork {
        block: other,
        holds: false,
        ..first.clone()
    };
    assert!(refs.found_fork(unproved.clone()).unwrap());
    assert!(
        !refs
            .found_fork(LogFork {
                theirs: head(2, 7),
                ..unproved.clone()
            })
            .unwrap(),
        "one that holds nothing either leaves the first"
    );
    let served = LogFork {
        block: other,
        from: HeadFrom::Server,
        holds: true,
        ..first.clone()
    };
    assert!(
        refs.found_fork(served.clone()).unwrap(),
        "one that holds takes its place"
    );
    assert_eq!(refs.log_fork(other), Some(served));

    drop(refs);
    let _ = std::fs::remove_file(&path);
}
