use super::*;

use be_block_content::ChildChange;

use crate::{KeptCarried, KeptChange, KeptEdit, OpenEdits};

/// Kept edits are be-wasm-schema's bytes, sealed: they open as they were kept.
#[tokio::test]
async fn kept_edits_open_as_they_were_kept() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let block = workspace(&owner, "Roadmap").await;

    let edits = vec![
        KeptEdit::Frame {
            editor: 1,
            bytes: b"typed".to_vec(),
        },
        KeptEdit::Change(KeptChange::Child(ChildChange::Reorder {
            block: Uuid::from_u128(2),
            after: None,
        })),
    ];
    let carried = vec![KeptCarried {
        through: 2,
        operation: Some(vec![4]),
    }];
    owner
        .keep_open_edits(
            block,
            OpenEdits::default(),
            (1..).zip(edits.clone()).collect(),
            Vec::new(),
            true,
            carried.clone(),
        )
        .await
        .unwrap();
    let (_, opened) = owner.open_edits(block).expect("kept");
    assert_eq!(opened.unwrap(), (edits.clone(), carried));

    harness.stop().await;
}
