use be_block_protocol::MAX_NOTIFICATION_BYTES;

use crate::{MAX_NOTIFICATION_TEXT, Notification};

/// What a notification seals is its domain, then be-wasm-schema's bytes, which read back as
/// written; the longest text fits the push with room for the seal.
#[test]
fn a_notification_is_sealed_in_the_one_format() {
    let notification = Notification {
        organization: uuid::Uuid::from_u128(1),
        block: uuid::Uuid::from_u128(2),
        sender: uuid::Uuid::from_u128(3),
        sent: 1_700_000_000_000,
        text: "é".repeat(MAX_NOTIFICATION_TEXT),
    };
    let bytes = notification.encode();
    assert!(
        bytes.len() + 64 <= MAX_NOTIFICATION_BYTES,
        "{} bytes",
        bytes.len()
    );
    let opened = Notification::decode(&bytes).expect("opens");
    assert_eq!(opened.text, "é".repeat(MAX_NOTIFICATION_TEXT / 2));
    assert_eq!(
        Notification {
            text: opened.text.clone(),
            ..notification
        },
        opened
    );
    let body = bytes
        .strip_prefix(b"be3 notification\0".as_slice())
        .expect("its domain first");
    assert_eq!(
        be_wasm_schema::decode_canonical::<Notification>(body),
        Ok(opened)
    );
    assert!(Notification::decode(b"be3 notification\0\xff").is_err());
}
