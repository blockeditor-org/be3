use be_block_keys::{RecoveryPhrase, Step, check_log};
use uuid::Uuid;

use super::*;
use crate::tests::log_of;

/// A kept access log of which a row does not read, as one a newer build wrote may not (a level
/// this one does not know), is had again from the server and checked afresh, that log alone: the
/// others are kept as they were.
#[test]
fn a_kept_log_a_place_of_which_does_not_read_is_had_again() {
    let path = std::env::temp_dir().join(format!("be-client-refs-{}.sqlite3", Uuid::new_v4()));
    let scope = Scope {
        server: "server".to_owned(),
        account: Uuid::new_v4(),
        organization: Uuid::new_v4(),
    };
    let [placed, headed, other] = [(); 3].map(|()| Uuid::new_v4());
    let creator = RecoveryPhrase::generate().secret();
    let kept = |block: Uuid| {
        let root = be_block_keys::Entry::root(&creator, [1; 16], log_of(block));
        let steps = vec![Step::from(root.clone())];
        let checked = check_log(log_of(block), root.hash(), &steps, &|_| None).unwrap();
        KeptLog {
            head: root.hash(),
            place: 0,
            lowering_place: 0,
            current: vec![root.hash()],
            levels: vec![([1; 16], be_block_keys::Level::Manage)],
            vouched: Vec::new(),
            checked: Some(checked),
            steps,
        }
    };
    {
        let refs = RefsDb::open(&path).unwrap().scope(scope.clone()).unwrap();
        for block in [placed, headed, other] {
            refs.keep_log(block, kept(block)).unwrap();
        }
        let mut key = placed.as_bytes().to_vec();
        key.extend(0u64.to_be_bytes());
        refs.write(vec![
            Row {
                table: Table::LogPlace,
                key,
                value: Some(vec![VERSION, 0xff]),
            },
            Row {
                table: Table::Logs,
                key: headed.as_bytes().to_vec(),
                value: Some(vec![VERSION, 0xff]),
            },
        ])
        .unwrap();
    }
    let refs = RefsDb::open(&path).unwrap().scope(scope).unwrap();
    assert_eq!(
        refs.kept_logs(),
        vec![(other, kept(other))],
        "a log that does not read is had again, and the whole one is kept"
    );
    drop(refs);
    let _ = std::fs::remove_file(&path);
}
