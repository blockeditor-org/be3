use super::*;

#[test]
fn every_older_database_is_brought_to_the_schema() {
    sqlite::DATABASE.check().unwrap();
}
