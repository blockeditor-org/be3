use super::*;
use be_lib_parts::Part;

#[test]
fn the_head_of_a_payload_loads_without_it_and_any_other_content_whole() {
    let store = CountingStore::default();
    let vault = Vault::new(store.clone(), keys(9)).with_chunker(ChunkerConfig::SMALL);
    let payload = pseudorandom(64 * 1024, 2);
    let header = be_wasm_schema::encode_head(&"a header", payload.len() as u64).unwrap();
    let manifest = vault
        .write(
            id(9),
            CONTENT,
            Part::node(vec![Part::from(&header), Part::from(&payload)]),
        )
        .unwrap();

    let before = store.reads();
    let stored = vault.load_content(&manifest).unwrap();
    assert_eq!(stored.bytes, header);
    assert_eq!(stored.length(), (header.len() + payload.len()) as u64);
    let root = stored.root.clone().unwrap();
    assert!(stored.holds(&root.children[0]));
    assert!(!stored.holds(&root.children[1]));
    assert!(
        store.reads() - before <= 3,
        "loading the header read {} objects",
        store.reads() - before
    );

    let payload_part = root.children[1].reference;
    assert_eq!(
        vault.read_part(payload_part, 1000, 24).unwrap(),
        payload[1000..1024]
    );

    let whole = vault.write(id(9), CONTENT, &payload).unwrap();
    assert_eq!(vault.load_content(&whole).unwrap().bytes, payload);

    // A first part that is a message of its own says nothing of what comes after it.
    let first = be_wasm_schema::encode(&"a message").unwrap();
    let parts = Part::node(vec![Part::from(&first), Part::from(&payload)]);
    let manifest = vault.write(id(9), CONTENT, parts).unwrap();
    let stored = vault.load_content(&manifest).unwrap();
    assert_eq!(stored.bytes, [first, payload].concat());
    assert_eq!(stored, vault.load(&manifest).unwrap());
}
