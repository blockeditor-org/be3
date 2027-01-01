use be_block_commit::CommitId;
use be_block_graph::{Access, BlockParent};
use be_block_protocol::{BlockSummary, EscrowKey, JournalBase, JournalEntry, KeySet};
use be_lib_parts::Hash;
use uuid::Uuid;

use super::super::announcements::{Made, Waiting};
use super::*;

fn commit(seed: &[u8]) -> CommitId {
    CommitId::from_hash(Hash::of(seed))
}

fn escrow() -> EscrowKey {
    EscrowKey {
        id: Uuid::new_v4(),
        epoch: 3,
        public: [1; 32],
        head: [4; 32],
        maker: Uuid::new_v4(),
        signature: vec![3; 64],
    }
}

/// Every record the refs database keeps reads back as it was written, with each optional field
/// absent and present.
#[test]
fn every_record_reads_back_with_each_option_none_and_some() {
    let block = Uuid::new_v4();
    for some in [false, true] {
        reads_back(&Session {
            role: OrganizationRole::Editor,
            kind: OrganizationKind::Personal,
            escrows: vec![escrow()],
            pinned: crate::contacts::Pinned {
                root: some.then_some([4; 32]),
                escrow: some.then_some(escrow()),
                ..crate::contacts::Pinned::default()
            },
            server: some.then_some(be_block_protocol::ServerAccount {
                account: Uuid::new_v4(),
                public: [4; 32],
            }),
            server_offset: some.then_some(-17),
            database: some.then(Uuid::new_v4),
            rest: be_wasm_schema::Unknown::default(),
        });
        let pending = Pending {
            block,
            commit: commit(b"commit"),
            expected: some.then_some(commit(b"expected")),
            parents: vec![commit(b"parent")],
            chunks: vec![Hash::of(b"chunk")],
            time: 5,
            pinned: some,
            whole: false,
            references: vec![Uuid::new_v4()],
            metadata: vec![6],
            journals: InJournals {
                seal: some.then_some(be_block_protocol::JournalSeal {
                    tag: Hash::of(b"build"),
                    run: be_block_commit::Run {
                        order: 5,
                        number: 3,
                    },
                    base: be_block_protocol::JournalBase {
                        commit: Some(commit(b"commit")),
                        sequence: 9,
                        state: vec![10],
                        parts: Vec::new(),
                    },
                }),
                journaled: some,
                numbered: vec![be_block_protocol::Journal {
                    tag: Hash::of(b"build"),
                    run: be_block_commit::Run {
                        order: 5,
                        number: 3,
                    },
                    base: be_block_protocol::JournalBase {
                        commit: some.then_some(commit(b"base")),
                        sequence: 9,
                        state: vec![10],
                        parts: vec![Hash::of(b"part")],
                    },
                    entries: Vec::new(),
                    lost: false,
                }],
            },
        };
        let creation = Creation {
            block,
            content_type: Uuid::new_v4(),
            parent: BlockParent::Root,
            metadata: vec![7],
            references: vec![Uuid::new_v4()],
            key: Uuid::new_v4(),
            keys: KeySet {
                keys: Vec::new(),
                wrapped: Vec::new(),
            },
            owner_only: some,
            root: vec![8],
            placement: vec![9],
            unchecked: some,
        };
        let moving = Moving {
            block,
            parent: BlockParent::Block(Uuid::new_v4()),
            from: some.then_some(BlockParent::Detached),
            unplaced: some.then(|| be_block_graph::Unplaced {
                over: Some(commit(b"parent")),
            }),
        };
        let defining = Defining {
            block,
            metadata: vec![8],
            references: Vec::new(),
            from: some.then(|| DefinedIn {
                account: Uuid::new_v4(),
                organization: Uuid::new_v4(),
                version: 4,
            }),
        };
        for op in [
            Op::Publish(pending.clone()),
            Op::Create(creation.clone()),
            Op::Move(moving.clone()),
            Op::Define(defining.clone()),
            Op::Append(Appending {
                block,
                id: Uuid::new_v4(),
                payload: vec![11],
                signature: vec![12; 64],
                announces: None,
                redacts: None,
            }),
            Op::Append(Appending {
                block,
                id: Uuid::new_v4(),
                payload: vec![11],
                signature: vec![12; 64],
                announces: Some(crate::refs::Made {
                    key: "a message".into(),
                    sealed: vec![14],
                    several: "{count} new messages".into(),
                    mentions: vec![Uuid::new_v4()],
                }),
                redacts: Some(3),
            }),
        ] {
            reads_back(&kept_ops::Waits::to(&op).unwrap());
        }
        let mut frontier = be_block_keys::merkle::Frontier::default();
        frontier.push([13; 32]);
        let creator = be_block_keys::RecoveryPhrase::generate().secret();
        let root = be_block_keys::Entry::root(
            &creator,
            [1; 16],
            crate::tests::log_of(Uuid::from_bytes([2; 16])),
        );
        reads_back(&KeptLog {
            head: root.hash(),
            place: 0,
            lowering_place: 0,
            current: vec![root.hash()],
            levels: vec![([1; 16], be_block_keys::Level::Manage)],
            vouched: vec![([3; 16], [4; 16], [5; 32])],
            checked: some.then(|| {
                be_block_keys::check_log(
                    crate::tests::log_of(Uuid::from_bytes([2; 16])),
                    root.hash(),
                    &[root.clone()],
                    &|_| None,
                )
                .unwrap()
            }),
            steps: match some {
                true => vec![be_block_keys::Step::from(root.clone())],
                false => Vec::new(),
            },
        });
        reads_back(&KeptLogHead {
            size: 1,
            root: [13; 32],
            frontier: some.then_some(frontier),
        });
        let entry = be_block_protocol::LogEntry {
            seq: 3,
            id: Uuid::new_v4(),
            author: Uuid::new_v4(),
            arrival: 1_000,
            payload_hash: Hash::of(b"payload"),
            signature: vec![14; 64],
            payload: some.then(|| vec![15]),
        };
        reads_back(&kept_rows::KeptEntry::to(&entry).unwrap());
        reads_back(&SetAside {
            count: 2,
            kept: some.then(|| OpenEdits {
                origin: 1,
                numbering: be_block_session::Numbering::default().next_run(2),
                submitted_through: 3,
                positions: be_block_session::Positions {
                    commit: None,
                    restarts: 4,
                },
                edits: std::collections::BTreeMap::from([(1, vec![5])]),
                carried: vec![vec![6]],
            }),
        });
        reads_back(&Unsent {
            head: some.then_some(commit(b"head")),
            since: 9,
            ops: vec![Op::Publish(pending)],
            refused: some.then_some(crate::refs::Aside::Refused(ErrorCode::OverQuota)),
        });
        reads_back(&some.then_some(ListedBlock {
            root: Uuid::new_v4(),
            content_type: Uuid::new_v4(),
            head: some.then_some(commit(b"listed")),
        }));
        // Refused entries, redactions, name cards and replaced commits.
        reads_back(&RefusedEntry {
            id: Uuid::new_v4(),
            payload: vec![1, 2],
            why: "over quota".into(),
            since: 4,
        });
        reads_back(&3u64);
        reads_back(&(
            [8u8; 32],
            be_block_keys::NameCard {
                account: [9; 16],
                display_name: "Ada".into(),
                email: "ada@example.com".into(),
                dated: 10,
            },
        ));
        reads_back(&(Uuid::new_v4(), commit(b"after")));
        // Heads, contacts, names, unmade blocks and awaited keys.
        reads_back(&commit(b"head"));
        reads_back(&vec![(Uuid::new_v4(), "Ada".to_owned())]);
        reads_back(&vec![(
            Uuid::new_v4(),
            crate::contacts::OwnContact {
                card: be_block_keys::ContactCard {
                    account: [1; 16],
                    public: be_block_keys::RecoveryPublic([2; 32]),
                    signing: be_block_keys::SigningPublic([3; 32]),
                    display_name: "Ada".into(),
                    email: "ada@example.com".into(),
                    rest: Default::default(),
                },
                verified: 4,
                through: 5,
                holds: some.then_some(be_block_keys::RecoveryPublic([6; 32])),
                rest: Default::default(),
            },
        )]);
        reads_back(&vec![Uuid::new_v4()]);
        reads_back(&std::collections::BTreeSet::from([[6u8; 32], [7; 32]]));
        reads_back(&vec![KnownSigner {
            key: [5; 32],
            verified: some,
            replaced: some.then_some(7),
            superseded: some,
        }]);
        reads_back(&JournalHead {
            tag: Hash::of(b"tag"),
            run: be_block_commit::Run {
                order: u64::MAX,
                number: 2,
            },
            base: JournalBase {
                commit: some.then_some(commit(b"base")),
                sequence: 4,
                state: vec![9],
                parts: Vec::new(),
            },
            base_here: some,
            own: 7,
            order: be_block_session::Sequencer {
                sequence: 5,
                barrier: 3,
            },
        });
        reads_back(&JournalEntry {
            sequence: 5,
            origin: 7,
            counter: 8,
            base: 4,
            floor: 3,
            received: some.then_some(1_000),
            payload: vec![10],
        });
        for sent in [false, true] {
            reads_back(&Waiting {
                order: 11,
                sent,
                made: Made {
                    key: "key".to_owned(),
                    sealed: vec![12],
                    several: "several".to_owned(),
                    mentions: vec![Uuid::new_v4()],
                },
            });
        }
        let mut summary = BlockSummary::no_access(block, Uuid::new_v4(), Access::View);
        if some {
            summary.author = Some(Uuid::new_v4());
            summary.parent = Some(BlockParent::Root);
            summary.head = Some(commit(b"summary"));
            summary.version = Some(13);
            summary.key = Some(Uuid::new_v4());
            summary.scope = Some(Uuid::new_v4());
        }
        reads_back(&kept_rows::KeptSummary::to(&summary).unwrap());
    }
}
