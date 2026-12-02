use super::*;

use crate::{KeptChange, KeptEdit, KeptSubmission, OpenEdits};

/// Kept edits are be-wasm-schema's bytes, sealed: they open as they were kept. One a later
/// build kept, which this build cannot replay, makes the block's kept edits not open, so the
/// host sets them aside, never given to a replica to send.
#[tokio::test]
async fn a_kept_edit_a_later_build_wrote_is_never_replayed() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let block = workspace(&owner, "Roadmap").await;

    let edits = vec![
        KeptEdit::Frame {
            editor: 1,
            bytes: b"typed".to_vec(),
        },
        KeptEdit::Change(KeptChange::ReorderChild {
            block: Uuid::from_u128(2),
            after: None,
        }),
    ];
    let submissions = vec![KeptSubmission {
        counter: 3,
        through: 2,
        payload: vec![4],
    }];
    owner
        .keep_open_edits(
            block,
            OpenEdits::default(),
            (1..).zip(edits.clone()).collect(),
            Vec::new(),
            false,
            submissions.clone(),
        )
        .await
        .unwrap();
    let (_, opened) = owner.open_edits(block).expect("kept");
    assert_eq!(opened.unwrap(), (edits.clone(), submissions));

    // Variant 9 of a kept edit, which this build does not know.
    let mut w = be_wasm_schema::Writer::new();
    w.empty(be_wasm_schema::Key::flagged(9, false, false));
    let later: KeptEdit = be_wasm_schema::decode(&w.into_bytes()).unwrap();
    assert!(later.is_later());
    owner
        .keep_open_edits(
            block,
            OpenEdits::default(),
            vec![(3, later)],
            Vec::new(),
            false,
            Vec::new(),
        )
        .await
        .unwrap();
    let (_, opened) = owner.open_edits(block).expect("kept");
    assert!(opened.is_err(), "a later build's edit was given to replay");

    harness.stop().await;
}
