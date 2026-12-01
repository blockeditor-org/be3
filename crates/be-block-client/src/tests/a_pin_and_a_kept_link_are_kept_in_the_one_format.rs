use be_block_keys::RecoveryPublic;
use be_block_protocol::{EscrowKey, Invitation, LinkKind};

use crate::contacts::{KeptLink, Pinned};

/// What an account pins for an organization and the links its block keeps are be-wasm-schema's
/// bytes: they read back as written, and other bytes are refused.
#[test]
fn a_pin_and_a_kept_link_are_kept_in_the_one_format() {
    let pinned = Pinned {
        root: Some([3; 32]),
        escrow: Some(EscrowKey {
            id: uuid::Uuid::from_u128(1),
            epoch: 2,
            public: [4; 32],
            head: [5; 32],
            maker: uuid::Uuid::from_u128(6),
            signature: vec![7; 64],
        }),
        made: 8,
    };
    let bytes = pinned.encode();
    assert_eq!(Pinned::decode(&bytes), Some(pinned.clone()));
    assert_eq!(
        be_wasm_schema::decode_canonical::<Pinned>(&bytes),
        Ok(pinned)
    );
    assert_eq!(Pinned::default().encode(), Vec::<u8>::new());
    assert_eq!(Pinned::decode(&[0xff]), None);

    for kind in [
        LinkKind::Contact,
        LinkKind::Invitation(Invitation {
            organization: uuid::Uuid::from_u128(9),
            escrow: vec![10; 48],
        }),
    ] {
        let kept = KeptLink {
            code: vec![11; 16],
            kind,
            made: 12,
            public: RecoveryPublic([13; 32]),
        };
        let bytes = kept.encode();
        let back = KeptLink::decode(&bytes).expect("reads back");
        assert_eq!((back.made, back.public), (kept.made, kept.public));
        assert_eq!(back.encode(), bytes);
    }
    assert!(KeptLink::decode(&[0xff]).is_none());
}
