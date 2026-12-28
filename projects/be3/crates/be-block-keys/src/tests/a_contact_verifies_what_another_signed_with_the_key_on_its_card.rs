use super::*;

#[test]
fn a_contact_verifies_what_another_signed_with_the_key_on_its_card() {
    let ada = RecoveryPhrase::generate().secret();
    let code = InviteCode::generate();
    let card = ContactCard {
        account: [7; 16],
        public: ada.public(),
        signing: ada.signing(),
        display_name: "Ada".into(),
        email: "ada@example.com".into(),
        rest: Default::default(),
    };
    let opened = ContactCard::open(&code, CardRole::Owner, &card.seal(&code, CardRole::Owner))
        .unwrap()
        .signing;
    let wrote = |block: [u8; 16], said: u8| Statement::LogEntry {
        organization: ORGANIZATION,
        block,
        id: [5; 16],
        said: [said; 32],
    };
    let entry = wrote([1; 16], 1);
    let signature = ada.sign(&entry);
    assert!(opened.verifies(&entry, &signature));
    assert!(
        !opened.verifies(&wrote([1; 16], 2), &signature),
        "it says something else than was signed"
    );
    assert!(
        !opened.verifies(&wrote([2; 16], 1), &signature),
        "a signature made for one block never verifies in another"
    );
    let mallory = RecoveryPhrase::generate().secret();
    assert!(
        !opened.verifies(&entry, &mallory.sign(&entry)),
        "someone else's signature is not Ada's"
    );
    let mut flipped = signature.clone();
    flipped[0] ^= 1;
    assert!(!opened.verifies(&entry, &flipped));
    assert!(!opened.verifies(&entry, &signature[..63]));
    assert!(!opened.verifies(&entry, &[]));
    assert_ne!(
        ada.signing().0,
        ada.public().0,
        "the signing key is derived apart from the identity key"
    );
    assert_eq!(
        RecoverySecret::from_bytes(ada.to_bytes()).signing(),
        ada.signing(),
        "the same secret always derives the same signing key"
    );
}
