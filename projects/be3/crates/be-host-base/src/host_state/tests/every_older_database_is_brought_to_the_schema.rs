use super::*;

#[test]
fn every_older_database_is_brought_to_the_schema() {
    kept::DATABASE.check(&[]).unwrap();
}
