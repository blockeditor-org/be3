use super::*;

use crate::{KeptEdit, OpenEdits};

/// The server names a key of the block that this device does not hold yet: what is typed meanwhile
/// is kept on the device under the key it has, and opens, but nothing is sealed to be sent.
#[tokio::test]
async fn edits_are_kept_under_an_older_key_while_the_newest_is_not_here() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let block = workspace(&owner, "Roadmap").await;
    let mut named = owner.summary(block).await.unwrap();
    named.key = Some(Uuid::from_u128(9));
    owner.note(&[named]);
    let sealing = owner.sealing_key(block).await;
    assert!(
        matches!(sealing, Err(ClientError::Locked(_))),
        "{sealing:?}"
    );

    let edit = KeptEdit::Frame {
        editor: 1,
        bytes: b"typed".to_vec(),
    };
    owner
        .keep_open_edits(
            block,
            OpenEdits::default(),
            vec![(1, edit.clone())],
            Vec::new(),
            true,
            Vec::new(),
        )
        .await
        .expect("it is kept");
    let (_, opened) = owner.open_edits(block).expect("kept");
    assert_eq!(opened.unwrap(), (vec![edit], Vec::new()));

    harness.stop().await;
}
