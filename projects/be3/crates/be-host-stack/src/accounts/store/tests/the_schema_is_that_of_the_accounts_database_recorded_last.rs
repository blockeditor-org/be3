use super::every_kept_accounts_database_opens_with_all_it_holds::KEPT;
use super::*;

#[test]
fn the_schema_is_that_of_the_accounts_database_recorded_last() {
    let creates = |sql: &str| -> Vec<String> {
        let statements = sql.split(';').map(|statement| {
            let words: Vec<&str> = statement.split_whitespace().collect();
            words.join(" ")
        });
        statements
            .filter(|statement| statement.starts_with("CREATE "))
            .collect()
    };
    let last = KEPT.last().expect("one is recorded");
    assert_eq!(creates(last), creates(SCHEMA), "record a database of it");
}
