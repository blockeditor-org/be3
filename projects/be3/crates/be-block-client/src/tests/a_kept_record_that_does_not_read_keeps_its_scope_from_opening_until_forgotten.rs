use super::*;

/// A row that does not read and holds what every block is judged by (whom this device trusts by
/// which key) is not left out without a word, as if it were not there: the scope does not open, and
/// says why, until it is forgotten. A row of what is found again (a checked log) is left out.
#[tokio::test]
async fn a_kept_record_that_does_not_read_keeps_its_scope_from_opening_until_forgotten() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let file = RefsFile::new();
    let store = MemoryStore::new();
    {
        let refs = file.open();
        let laptop = harness.device(&owner, &refs, &store).await;
        workspace(&laptop, "Team").await;
    }
    let damage = |kind: u8| {
        let damaged = rusqlite::Connection::open(&file.0)
            .unwrap()
            .execute(
                "INSERT INTO refs (server, account, organization, kind, key, value)
                 SELECT server, account, organization, ?1, ?2, X'01ff'
                 FROM refs WHERE kind = 1",
                rusqlite::params![kind, be_wasm_schema::encode(&Uuid::from_u128(1)).unwrap()],
            )
            .unwrap();
        assert_eq!(damaged, 1);
    };
    let open = || {
        let config = harness.config(&owner, &file.open());
        Peer::cached(config, owner.account(), store.clone())
    };

    damage(refs::Table::Logs.code());
    open().unwrap();

    damage(refs::Table::Signers.code());
    let error = open().err().expect("it does not open");
    assert!(error.misread().is_some(), "{error}");

    let config = harness.config(&owner, &file.open());
    let organization = config.organization.expect("the owner's");
    file.open()
        .forget(&config.url, owner.account(), organization)
        .unwrap();
    let error = open().err().expect("nothing is kept");
    assert!(error.misread().is_none(), "{error}");

    harness.stop().await;
}
