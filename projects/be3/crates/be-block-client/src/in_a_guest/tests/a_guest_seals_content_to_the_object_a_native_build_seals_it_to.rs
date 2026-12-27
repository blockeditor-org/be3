use super::*;
use be_block_store::{ContentKey, Keyring, ObjectStore, Vault};

/// Content deduplicates across devices only while each packs it to the same bytes, whatever zstd
/// was compiled for. be-block-store's own test holds a native build to a recorded object.
#[test]
fn a_guest_seals_content_to_the_object_a_native_build_seals_it_to() {
    let (id, key) = (uuid::Uuid::from_u128(5), [9; 32]);
    let content: Vec<u8> = (0..20_000u32)
        .flat_map(|at| format!("{} is line {at}\n", at.wrapping_mul(2_654_435_761)).into_bytes())
        .collect();
    let keys = Keyring::new();
    keys.insert(id, ContentKey::from_bytes(key), id);
    let vault = Vault::new(MemoryStore::new(), keys);
    let manifest = vault.write(id, id, &content[..]).expect("it is written");
    let root = manifest.root.expect("it has content");
    let native = vault.store().get(root.hash()).expect("the store reads");
    let native = native.expect("the store holds it");
    assert!(native.len() < content.len(), "it is packed");

    let directory = std::env::temp_dir().join(format!(
        "be-block-client-guest-testing-seal-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    let (mut guest, woken) = spawn(directory.clone());
    let ask = Ask::Seal { id, key, content };
    guest
        .send(vec![ask.frame()])
        .expect("the guest takes the ask");
    match told(&mut guest, &woken) {
        Told::Sealed { object } => assert!(object == native, "the guest sealed other bytes"),
        other => panic!("the guest sealed nothing: {other:?}"),
    }
    let _ = std::fs::remove_dir_all(&directory);
}
