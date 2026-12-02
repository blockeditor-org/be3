use super::*;

use be_block_protocol::{MAX_NOTIFICATION_BYTES, PushMessage};

use crate::{MAX_NOTIFICATION_TEXT, Notification};

/// What a notification seals is its domain, then be-wasm-schema's bytes, which read back as
/// written; the longest text, sealed under a block's key, fits a push.
#[tokio::test]
async fn a_notification_is_sealed_in_the_one_format() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let (_, secret) = open_and_secret(&owner).await;
    let sent = 1_700_000_000_000;
    let notification = Notification {
        organization: Uuid::nil(),
        block: secret,
        sender: owner.account(),
        sent,
        text: "é".repeat(MAX_NOTIFICATION_TEXT),
    };
    let sealed = owner
        .seal_notification(&notification)
        .await
        .expect("fits a push");
    assert!(
        sealed.len() <= MAX_NOTIFICATION_BYTES,
        "{} bytes",
        sealed.len()
    );
    let opened = owner
        .open_notification(
            &PushMessage {
                organization: Uuid::nil(),
                block: secret,
                sender: owner.account(),
                sealed,
            },
            sent + 1,
        )
        .expect("opens");
    assert_eq!(opened.text, "é".repeat(MAX_NOTIFICATION_TEXT / 2));

    let bytes = notification.encode();
    let body = bytes
        .strip_prefix(b"be3 notification\0".as_slice())
        .expect("its domain first");
    let decoded = be_wasm_schema::decode_canonical::<Notification>(body).expect("canonical");
    assert_eq!(decoded.text, opened.text);
    assert!(Notification::decode(b"be3 notification\0\xff").is_err());
}
