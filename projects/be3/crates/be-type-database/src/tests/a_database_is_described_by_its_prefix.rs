use super::*;
use crate::database::{Database, DatabaseContent};

#[test]
fn a_database_is_described_by_its_prefix() {
    let mut database = Database::default();
    let longest = "p".repeat(metadata::MAX_NAME_BYTES);
    for (prefix, told) in [
        (" BE ".to_owned(), "BE".to_owned()),
        (longest.repeat(1000), longest),
    ] {
        database.prefix = prefix;
        let content = DatabaseContent::new(&database);
        let described = BlockMetadata {
            derived: derived_metadata(&content),
            ..BlockMetadata::default()
        };
        assert_eq!(described.get(&metadata::ROW_PREFIX), Some(told));
        assert_eq!(content.name(), None);
    }
}
