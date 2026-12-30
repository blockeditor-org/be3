use be_block_protocol::{ErrorCode, Organization, OrganizationKind, OrganizationRole};
use be_block_store::{Ledger, Noted};

use super::*;

/// The frozen tables that no device kept by be-tool-frozen has a row of, each with the key and the
/// value of one as the build that froze them wrote it. No row is ever edited.
const KEPT: &[(Table, &str, &str)] = &[
    (
        Table::Unsent,
        "1500000000000000000000000000000001",
        "18291720060606060606060606060606060606060606060606060606060606060606060621074803180170",
    ),
    (
        Table::Workspaces,
        "10",
        "1822192008011d150000000000000000000000000000000227045465616d380110480110",
    ),
    (
        Table::Held,
        "1500000000000000000000000000000001",
        "17201313131313131313131313131313131313131313131313131313131313131313",
    ),
    (
        Table::LetGo,
        "1500000000000000000000000000000001",
        "184618441500000000000000000000000000000001250000000000000000000000000000000237200a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a",
    ),
    (Table::Dropped, "1500000000000000000000000000000001", "10"),
    (
        Table::Unmade,
        "1500000000000000000000000000000001",
        "18141912050100000000000000000000000000000002",
    ),
    (
        Table::NotAppended,
        "15000000000000000000000000000000012114",
        "1821150000000000000000000000000000000227030808083707726566757365644109",
    ),
    (
        Table::LogRedactions,
        "1500000000000000000000000000000001",
        "18021115",
    ),
    (
        Table::LogForks,
        "1500000000000000000000000000000001",
        "18ae15000000000000000000000000000000012824110227200b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b3824110227200c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c47200d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d59230701200e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e680140780110810f9101",
    ),
    (
        Table::Replaced,
        "150000000000000000000000000000000127201212121212121212121212121212121212121212121212121212121212121212",
        "182217201616161616161616161616161616161616161616161616161616161616161616",
    ),
    (
        Table::Unnamed,
        "17200404040404040404040404040404040404040404040404040404040404040404270573746f7265",
        "1833150000000000000000000000000000000127200505050505050505050505050505050505050505050505050505050505050505",
    ),
    (
        Table::Awaited,
        "1500000000000000000000000000000001",
        "182519230701201010101010101010101010101010101010101010101010101010101010101010",
    ),
    (
        Table::Unsure,
        "1500000000000000000000000000000001",
        "180e190c080109190607010311111120",
    ),
];

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn bytes(hex: &str) -> Vec<u8> {
    let pairs = (0..hex.len()).step_by(2);
    pairs
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
        .collect()
}

#[test]
fn each_table_no_kept_device_has_a_row_of_reads_one_written_before() {
    let block = Uuid::from_u128(1);
    let id = Uuid::from_u128(2);
    let account = Uuid::from_u128(3);
    let commit = |byte| CommitId::from_hash(Hash::from_bytes([byte; 32]));
    let object = Hash::from_bytes([4; 32]);
    let noted = Noted {
        block,
        owner: Hash::from_bytes([5; 32]),
    };
    let ledger = |db: &RefsDb| DeviceLedger {
        backend: Arc::clone(&db.backend),
        store: b"store".to_vec(),
    };
    let company = Organization {
        id,
        name: "Team".to_owned(),
        kind: OrganizationKind::Company,
        role: OrganizationRole::Administrator,
        escrows: Vec::new(),
    };
    let unsent = Unsent {
        head: Some(commit(6)),
        since: 7,
        ops: Vec::new(),
        refused: Some(Aside::Refused(ErrorCode::PermissionDenied)),
    };
    let refused = RefusedEntry {
        id,
        payload: vec![8; 3],
        why: "refused".to_owned(),
        since: 9,
    };
    let listed = Some(ListedBlock {
        root: block,
        content_type: id,
        head: Some(commit(10)),
    });
    let head = |byte| KeptLogHead {
        size: 2,
        root: [byte; 32],
        frontier: None,
    };
    let fork = LogFork {
        block,
        ours: head(11),
        theirs: head(12),
        prefix: Some([13; 32]),
        proof: vec![[14; 32]],
        from: HeadFrom::Server,
        kind: ForkKind::Forked,
        found: Some(15),
        holds: true,
    };
    let entries = [[16; 32]].into();
    let sent = vec![SentLowering {
        records: vec![vec![17; 3]],
        op: None,
    }];
    let before = commit(18);
    let rows = [
        row!(Table::Unsent, &block, &unsent),
        row!(
            Table::Workspaces,
            &(),
            &kept_rows::KeptWorkspaces {
                organizations: vec![company.clone()],
            }
        ),
        row!(Table::Held, &block, &commit(19)),
        row!(Table::LetGo, &block, &kept_rows::KeptLetGo { listed }),
        row!(Table::Dropped, &block, &()),
        row!(
            Table::Unmade,
            &block,
            &kept_rows::KeptUnmade { keys: vec![id] }
        ),
        row!(Table::NotAppended, &place_key(block, 20), &refused),
        redactions_row(block, 21),
        row!(Table::LogForks, &block, &fork),
        row!(
            Table::Replaced,
            &ReplacedKey { block, before },
            &kept_rows::KeptReplacement { by: commit(22) }
        ),
        row!(
            Table::Unnamed,
            &ledger(&RefsDb::memory()).key(&object),
            &noted
        ),
        row!(Table::Awaited, &block, &kept_rows::KeptAwaited { entries }),
        row!(
            Table::Unsure,
            &block,
            &kept_rows::KeptUnsure { sent: sent.clone() }
        ),
    ];
    let written: Vec<_> = rows
        .iter()
        .map(|row| {
            let value = row.value.as_deref().unwrap();
            (row.table, hex(&row.key), hex(value))
        })
        .collect();
    let kept = || {
        KEPT.iter()
            .map(|(table, key, value)| (*table, (*key).to_owned(), (*value).to_owned()))
    };
    assert_eq!(
        written,
        kept().collect::<Vec<_>>(),
        "a build before reads or wrote these otherwise"
    );

    let db = RefsDb::memory();
    let scope = Scope {
        server: "server".to_owned(),
        account,
        organization: id,
    };
    for (table, key, value) in kept() {
        let row = Row {
            table,
            key: bytes(&key),
            value: Some(bytes(&value)),
        };
        let of = match table {
            Table::Workspaces => &RefsDb::account_scope(&scope.server, account),
            Table::Unnamed => &RefsDb::DEVICE,
            _ => &scope,
        };
        db.backend.write(of, vec![row]).unwrap();
    }
    assert_eq!(db.workspaces(&scope.server, account).unwrap(), [company]);
    assert_eq!(ledger(&db).noted().unwrap(), [(object, noted)]);
    let refs = db.scope(scope).unwrap();
    assert!(refs.unread.lock().unwrap().rows.is_empty());
    let state = refs.state.lock().unwrap();
    assert_eq!(state.unsent.get(&block), Some(&unsent));
    assert_eq!(state.held.get(&block), Some(&commit(19)));
    assert_eq!(state.let_go.get(&block), Some(&listed));
    assert!(state.dropped.contains(&block));
    assert_eq!(state.unmade.get(&block), Some(&vec![id]));
    assert_eq!(state.not_appended[&block].get(&20), Some(&refused));
    assert_eq!(state.log_redactions.get(&block), Some(&21));
    assert_eq!(state.log_forks.get(&block), Some(&fork));
    assert_eq!(state.replaced.get(&before), Some(&(block, commit(22))));
    assert_eq!(state.awaited.get(&block), Some(&[[16; 32]].into()));
    assert_eq!(state.unsure.get(&block), Some(&sent));
}
