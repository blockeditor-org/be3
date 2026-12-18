use be_block_protocol::{OrganizationKind, OrganizationRole};

use super::*;

/// The session row as postcard lays it out, with its pin as plain bytes.
#[derive(serde::Serialize)]
struct Laid<'a> {
    role: OrganizationRole,
    kind: OrganizationKind,
    escrows: Vec<EscrowKey>,
    #[serde(with = "serde_bytes")]
    pinned: &'a [u8],
    server: Option<be_block_protocol::ServerAccount>,
    server_offset: Option<i64>,
}

/// The session row, still serde, holds its pin as the pin's be-wasm-schema bytes: they read back
/// as written, and bytes that are no pin fail the row rather than read as some other pin.
#[test]
fn a_sessions_pin_travels_as_its_schema_bytes() {
    let pinned = crate::contacts::Pinned {
        root: Some([4; 32]),
        escrow: None,
        made: 9,
    };
    let laid = |pinned: &[u8]| {
        encode(&Laid {
            role: OrganizationRole::Editor,
            kind: OrganizationKind::Personal,
            escrows: Vec::new(),
            pinned,
            server: None,
            server_offset: Some(-3),
        })
    };
    let session: Session = decode(&laid(&pinned.encode())).expect("the row reads back");
    assert_eq!(session.pinned, pinned);
    assert_eq!(encode(&session), laid(&pinned.encode()));
    assert!(decode::<Session>(&laid(&[0xff, 0x00])).is_err());
}
