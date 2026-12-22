use super::*;

use crate::backup::{self, BackupKey, Directory};

#[tokio::test]
async fn a_backup_restores_into_a_server_that_serves_the_same_blocks() {
    let harness = Harness::start().await;
    let mut client = harness.member("keeper@example.com").await;
    let account = client.id();
    let organization = client.organization("notes").await;
    let author = Author::new(account);
    let block = client.create_block(BlockParent::Root).await;
    let (head, chunks) = author.compose(b"a note worth keeping\n", 1_000, None);
    let _ = client
        .publish(&author, block, head, chunks.clone(), None, 1_000)
        .await;

    let target = Directory(harness.directory.with_extension("backup"));
    let key = BackupKey::generate();
    let data_dir = harness.directory.clone();
    let report = tokio::task::spawn_blocking({
        let target = Directory(target.0.clone());
        let key = BackupKey::from_hex(&key.to_hex()).unwrap();
        move || backup::backup(&data_dir, None, &target, &key, std::time::SystemTime::now())
    })
    .await
    .unwrap()
    .expect("the backup runs while the server is up");
    assert!(report.uploaded > 0);
    assert_eq!(report.uploaded, report.objects);

    let again = backup::backup(
        &harness.directory,
        None,
        &target,
        &key,
        std::time::SystemTime::now() + Duration::from_secs(3600),
    )
    .unwrap();
    assert_eq!(
        again.uploaded, 0,
        "a second backup uploaded objects it had already sent"
    );

    let restored = harness.directory.with_extension("restored");
    assert!(
        backup::restore(&target, &BackupKey::generate(), &restored, None, None).is_err(),
        "another key opened the backup"
    );
    let report =
        backup::restore(&target, &key, &restored, None, None).expect("the backup restores");
    assert_eq!(
        report.snapshot, again.snapshot,
        "restore picked an older snapshot"
    );
    assert!(
        backup::restore(&target, &key, &restored, None, None).is_err(),
        "a restore wrote over a server"
    );
    assert!(backup::verify(&restored, None).unwrap().missing.is_empty());

    let token = client.token.clone();
    let before = database_of(&mut client).await;
    assert_eq!(
        before,
        database_of(&mut harness.second_connection(&token, organization).await).await
    );
    harness.stop().await;
    let revived = Harness::at(restored.clone()).await;
    let mut returning = revived.second_connection(&token, organization).await;
    assert_eq!(returning.read_block(block).await.head, Some(head));
    assert_ne!(
        before,
        database_of(&mut returning).await,
        "it numbers again what a device away may have sealed"
    );
    for chunk in &chunks {
        let response = returning.download(*chunk).await;
        assert!(
            matches!(response, Ok(Some(_))),
            "a chunk did not survive the restore"
        );
    }
    revived.stop().await;
    let _ = std::fs::remove_dir_all(&target.0);
}

async fn database_of(client: &mut TestClient) -> Uuid {
    let info = client
        .call(|peer| peer.read::<be_block_protocol::ServerInfo>(Query::ServerInfo))
        .await;
    info.unwrap().database
}
