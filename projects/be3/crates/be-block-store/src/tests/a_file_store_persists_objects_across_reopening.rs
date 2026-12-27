use super::*;

#[test]
fn a_file_store_persists_objects_across_reopening() {
    let root = std::env::temp_dir().join(format!("be-store-test-{}", Uuid::new_v4()));
    let data = pseudorandom(40_000, 41);
    let manifest = {
        let vault =
            Vault::new(FileStore::open(&root).unwrap(), keys(8)).with_chunker(ChunkerConfig::SMALL);
        let manifest = vault.write(id(8), CONTENT, &data).unwrap();
        let objects = vault.objects(&manifest).unwrap();
        vault.store().sync(&objects).unwrap();
        vault.store().sync(&objects).unwrap();
        manifest
    };

    let reopened =
        Vault::new(FileStore::open(&root).unwrap(), keys(8)).with_chunker(ChunkerConfig::SMALL);
    assert_eq!(reopened.read(&manifest).unwrap(), data);
    assert!(
        reopened
            .missing_objects(&manifest, 0, u64::MAX)
            .unwrap()
            .is_empty()
    );

    let dropped = *reopened.objects(&manifest).unwrap().last().unwrap();
    reopened.store().remove(dropped).unwrap();
    assert_eq!(
        reopened.missing_objects(&manifest, 0, u64::MAX).unwrap(),
        vec![dropped]
    );

    std::fs::remove_dir_all(&root).unwrap();
}
