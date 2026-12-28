use be_block_keys::{ContactCard, RecoveryPublic, SigningPublic};

use crate::contacts::{KeptContact, OwnContact};

/// A contact's card, the record the account keeps of it and a removal are be-wasm-schema's
/// bytes: they read back as written, and a record naming another account is refused.
#[test]
fn a_contact_is_kept_in_the_one_format() {
    let account = uuid::Uuid::from_u128(1);
    let card = ContactCard {
        account: account.into_bytes(),
        public: RecoveryPublic([2; 32]),
        signing: SigningPublic([3; 32]),
        display_name: "Ada".into(),
        email: "ada@example.com".into(),
        rest: Default::default(),
    };
    let bytes = card.encode();
    assert_eq!(ContactCard::decode(&bytes), Ok(card.clone()));
    assert_eq!(
        be_wasm_schema::decode_canonical::<ContactCard>(&bytes),
        Ok(card.clone())
    );
    assert!(ContactCard::decode(&[0xff]).is_err());

    let record = OwnContact {
        card,
        verified: 4,
        through: 5,
        holds: Some(RecoveryPublic([6; 32])),
        rest: Default::default(),
    };
    assert_eq!(
        OwnContact::decode(&record.encode(), account),
        Some(record.clone())
    );
    assert_eq!(
        OwnContact::decode(&record.encode(), uuid::Uuid::from_u128(7)),
        None
    );

    for kept in [
        KeptContact::Record(record),
        KeptContact::Removed {
            verified: 8,
            through: 9,
        },
    ] {
        assert_eq!(KeptContact::decode(&kept.encode(), account), Some(kept));
    }
}
