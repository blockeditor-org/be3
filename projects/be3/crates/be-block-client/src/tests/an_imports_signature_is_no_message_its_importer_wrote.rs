use super::*;

/// What an account signs importing an entry never verifies as something the account said itself,
/// not even as a message of the very bytes it sealed: what is signed says which of the two it is.
#[tokio::test]
async fn an_imports_signature_is_no_message_its_importer_wrote() {
    const APP: &str = "test.app";
    let harness = Harness::start().await;
    let importer = harness.owner("owner@example.com").await;
    let chat = workspace(&importer, "Chat").await;
    let original = crate::ExportedEntry {
        organization: Uuid::new_v4(),
        block: Uuid::new_v4(),
        seq: 7,
        id: Uuid::new_v4(),
        author: Uuid::new_v4(),
        arrival: 0,
        said: None,
        signature: Vec::new(),
        rest: be_wasm_schema::Unknown::default(),
    };
    let key = importer.sealing_key(chat).await.unwrap();
    let entry = importer.imported_entry(chat, key, (0, 1), &original);
    importer.kept_refs().push(entry.unwrap()).unwrap();
    importer.drain(|_| false).await.unwrap();
    let logged = importer.read_log(chat, 0, 1).await.unwrap().entries[0].clone();
    assert_eq!(logged.imported.as_ref(), Some(&original));

    let sealed = logged.entry.payload.as_ref().unwrap();
    let posing = crate::ExportedEntry {
        organization: importer.organization(),
        block: chat,
        seq: logged.entry.seq,
        id: logged.entry.id,
        author: importer.account(),
        arrival: logged.entry.arrival,
        said: Some(crate::Said {
            salt: [0; crate::LOG_SALT_BYTES],
            bytes: importer.open_for(chat, sealed).unwrap(),
        }),
        signature: logged.entry.signature.clone(),
        rest: be_wasm_schema::Unknown::default(),
    };
    assert_eq!(
        importer.verify_exported(APP, &posing).await.unwrap(),
        Some(Signer::Bad),
        "an import's signature verified as a message of its importer's"
    );
    harness.stop().await;
}
