use super::*;

/// A reader outside the session replays a journal on the head (`replay`): a restart in it,
/// whose floor is its own number so its base is always below it, is not skipped as one the
/// order passed over. Replay was not handed its commit, so it fails, and the reader reads the
/// head alone instead of edits made on the restart applied to what came before it. One from a seal
/// that holds no more of the order than the journal's base changes nothing, as in the session.
#[test]
fn replay_outside_a_session_refuses_a_journal_holding_a_restart() {
    let replayed = |sealed_through: u64| {
        let restart = crate::wire::Submitted {
            first: 1,
            through: 0,
            unanswered: false,
            entry: crate::wire::Entry::Reload {
                commit: CommitId::from_hash(Hash::of(b"the seal")),
                replaced: None,
                state: be_block_session::Payload::Inline(Vec::new()),
            },
        };
        let journal = be_sdk_type_api::Journal {
            tag: Hash::of(b"a build"),
            run: FIRST,
            base: be_sdk_type_api::JournalBase {
                commit: None,
                sequence: 0,
                state: Vec::new(),
                parts: Vec::new(),
            },
            entries: vec![be_sdk_type_api::JournalEntry {
                sequence: 2,
                origin: 1,
                counter: 1,
                base: sealed_through,
                floor: 2,
                received: None,
                payload: restart.encode(),
            }],
            lost: false,
        };
        let unread = be_block_content::PartReader::new(|_, _, _| {
            Box::pin(std::future::ready(Err("no part is read".to_owned())))
        });
        pollster::block_on(crate::replica::replay::<ProseContent>(
            None,
            outside(journal),
            unread,
        ))
    };
    assert!(replayed(1).is_err());
    let superseded = replayed(0).unwrap();
    assert_eq!(superseded.bytes, ProseContent::default().encode());
}
