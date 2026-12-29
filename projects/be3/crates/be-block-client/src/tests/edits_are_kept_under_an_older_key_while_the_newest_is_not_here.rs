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

    // Nothing sealed with the older key leaves the device.
    let submission = be_block_session::Submission {
        id: be_block_session::OpId {
            origin: 1,
            counter: 1,
        },
        base: 0,
        barrier: false,
        payload: b"typed".to_vec(),
    };
    let sent = owner.submit(block, BUILD, submission, true).await;
    let sent = sent.map(|_| ());
    assert!(matches!(sent, Err(ClientError::Locked(_))), "{sent:?}");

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
    owner.drain(|_| false).await.unwrap();
    let read = harness.second(&owner).await;
    let read = read.read_contents(&[(block, None)]).await.unwrap();
    let journal = read[0].journal.as_ref().expect("the journal reads");
    assert!(
        journal
            .as_ref()
            .is_none_or(|journal| journal.entries.is_empty()),
        "the server was sent none of it"
    );
    let (_, opened) = owner.open_edits(block).expect("kept");
    assert_eq!(opened.unwrap(), (vec![edit], Vec::new()));

    harness.stop().await;
}
