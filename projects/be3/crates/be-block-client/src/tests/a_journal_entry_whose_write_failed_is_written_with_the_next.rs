use be_block_protocol::JournalEntry;
use be_lib_parts::Hash;

use super::*;

/// This device could not write an entry the server numbered (its disk was full, say), which its
/// replica applied all the same. Offline from there, the device numbers on after it, and what
/// reaches the disk next takes the entry along: opened again, the journal holds every edit, and
/// never one past another it lacks.
#[test]
fn a_journal_entry_whose_write_failed_is_written_with_the_next() {
    let file = RefsFile::new();
    let database = file.open();
    let scope = refs::Scope {
        server: "server".to_owned(),
        account: Uuid::new_v4(),
        organization: Uuid::new_v4(),
    };
    let refs = database.scope(scope.clone()).unwrap();
    let block = Uuid::new_v4();
    let tag = Hash::of(b"the counter's module");
    let heard = |sequence| {
        let entry = JournalEntry {
            sequence,
            origin: 1,
            counter: sequence,
            base: sequence - 1,
            floor: 0,
            received: Some(1_000),
            payload: vec![],
        };
        refs.append_journal(block, tag, vec![entry])
    };
    let number = |counter| {
        let submission = be_block_session::Submission {
            id: be_block_session::OpId { origin: 1, counter },
            base: 3,
            barrier: false,
            payload: vec![],
        };
        refs.number_offline(block, tag, submission)
    };
    let written = || {
        let journal = file.open().scope(scope.clone()).unwrap().journal(block);
        let entries = journal.expect("the journal is kept").entries;
        entries
            .iter()
            .map(|entry| entry.sequence)
            .collect::<Vec<_>>()
    };

    heard(1).unwrap();
    refs.write_waiting().unwrap();
    database.refuse(refs::Table::JournalEntry, true);
    heard(2).unwrap();
    refs.write_waiting().unwrap_err();
    heard(3).unwrap();
    assert_eq!(number(4).unwrap().sequence, 4);
    refs.write_waiting().unwrap_err();
    assert_eq!(written(), [1]);

    database.refuse(refs::Table::JournalEntry, false);
    refs.write_waiting().unwrap();
    assert_eq!(written(), [1, 2, 3, 4]);
}
