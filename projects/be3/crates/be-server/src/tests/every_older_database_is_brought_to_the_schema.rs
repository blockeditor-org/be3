/// See `Database::check`: none is edited, and one is added as the schema changes.
const KEPT: &[&str] = &[include_str!("metadata.sql")];

#[test]
fn every_older_database_is_brought_to_the_schema() {
    crate::schema::DATABASE.check(KEPT).unwrap();
}
