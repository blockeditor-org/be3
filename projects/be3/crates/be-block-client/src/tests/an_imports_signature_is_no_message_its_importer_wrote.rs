use super::*;

/// What an account signs importing an entry never verifies as something the account said itself,
/// though whoever made the file it imported chose the entry so that its bytes are laid out as a
/// message's: its place and count, its block and its number are what a salt would be, and its id
/// an app's, framed.
#[tokio::test]
async fn an_imports_signature_is_no_message_its_importer_wrote() {
    const APP: &str = "test.app";
    let harness = Harness::start().await;
    let importer = harness.owner("owner@example.com").await;
    let chat = workspace(&importer, "Chat").await;
    let id = crate::peer::by_app(APP, b"");
    let crafted = crate::ExportedEntry {
        block: Uuid::new_v4(),
        seq: u64::MAX,
        id: Uuid::from_slice(&id).unwrap(),
        author: Uuid::new_v4(),
        arrival: 0,
        said: None,
        signature: Vec::new(),
    };
    // A count of two bytes puts the id right after what a salt would be.
    let (place, count) = (0, 128);
    let key = importer.sealing_key(chat).await.unwrap();
    let entry = importer.imported_entry(chat, key, (place, count), &crafted);
    importer.kept_refs().push(entry.unwrap()).unwrap();
    importer.drain(|_| false).await.unwrap();
    let logged = importer.read_log(chat, 0, 1).await.unwrap().entries[0].clone();
    assert_eq!(logged.imported.as_ref(), Some(&crafted));

    let signed = crafted.sealed(place, count);
    let (salt, rest) = signed.split_first_chunk().unwrap();
    let bytes = rest.strip_prefix(&id[..]).unwrap();
    let posing = crate::ExportedEntry {
        block: chat,
        seq: logged.entry.seq,
        id: logged.entry.id,
        author: importer.account(),
        arrival: logged.entry.arrival,
        said: Some(crate::Said {
            salt: *salt,
            bytes: bytes.to_vec(),
        }),
        signature: logged.entry.signature,
    };
    assert_eq!(
        importer.verify_exported(APP, &posing).await.unwrap(),
        Some(Signer::Bad),
        "an import's signature verified as a message of its importer's"
    );
}
