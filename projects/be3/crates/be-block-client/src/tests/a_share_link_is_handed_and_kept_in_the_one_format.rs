use crate::share_links::{Handed, HandedKey, KeptShare};

/// What a share link hands, sealed for its opener, and what the account's block keeps of one
/// are be-wasm-schema's bytes: they read back as written, and other bytes are refused.
#[test]
fn a_share_link_is_handed_and_kept_in_the_one_format() {
    let handed = Handed {
        scope: Some(HandedKey {
            key: uuid::Uuid::from_u128(1),
            carried: vec![4, 5, 6],
        }),
        block_root: [1; 32],
        organization_root: None,
        name: "Plans".into(),
    };
    let bytes = handed.encode();
    assert_eq!(Handed::decode(&bytes), Some(handed.clone()));
    assert_eq!(
        be_wasm_schema::decode_canonical::<Handed>(&bytes),
        Ok(handed)
    );
    assert_eq!(Handed::decode(&[0xff]), None);

    let kept = KeptShare {
        code: vec![9; 16],
        organization: uuid::Uuid::from_u128(2),
        block: uuid::Uuid::from_u128(3),
        root: [2; 32],
        made: true,
    };
    assert_eq!(KeptShare::decode(&kept.encode()), Some(kept));
}
