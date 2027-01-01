use super::*;

/// The number a table's rows are kept under says what they are, in every database there is: one is
/// never changed, nor used again.
#[test]
fn a_tables_number_never_changes() {
    let numbers = [
        (Table::Session, 1),
        (Table::Head, 2),
        (Table::Remote, 3),
        (Table::Listing, 4),
        (Table::Key, 5),
        (Table::Wrap, 6),
        (Table::Contacts, 7),
        (Table::Outbox, 8),
        (Table::Unsent, 9),
        (Table::Workspaces, 10),
        (Table::JournalBase, 11),
        (Table::JournalEntry, 12),
        (Table::Signers, 13),
        (Table::Announcement, 14),
        (Table::Summary, 15),
        (Table::Held, 16),
        (Table::LetGo, 17),
        (Table::ContactNames, 18),
        (Table::Objects, 19),
        (Table::OpenEdits, 20),
        (Table::SetAside, 21),
        (Table::Dropped, 22),
        (Table::Logs, 23),
        (Table::Unmade, 24),
        (Table::LogHead, 25),
        (Table::LogEntry, 26),
        (Table::NotAppended, 27),
        (Table::NameCards, 28),
        (Table::LogRedactions, 29),
        (Table::LogForks, 30),
        (Table::Replaced, 31),
        (Table::ListingEntry, 32),
        (Table::LogPlace, 33),
        (Table::Unnamed, 34),
        (Table::Awaited, 35),
        (Table::Unsure, 36),
        (Table::LocalThumbnail, 37),
        (Table::LocalThumbnailPicture, 38),
        (Table::OpenEdit, 39),
        (Table::ListedThrough, 40),
        (Table::ForGood, 41),
        (Table::Older, 42),
    ];
    assert_eq!(Table::ALL.map(|table| (table, table.code())), numbers);
}
