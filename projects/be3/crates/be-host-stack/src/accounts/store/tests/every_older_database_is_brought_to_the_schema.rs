use super::every_kept_accounts_database_opens_with_all_it_holds::KEPT;
use super::*;

#[test]
fn every_older_database_is_brought_to_the_schema() {
    DATABASE.check(KEPT).unwrap();
}
