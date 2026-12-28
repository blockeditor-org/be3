#[test]
fn every_older_database_is_brought_to_the_schema() {
    crate::schema::DATABASE.check().unwrap();
}
