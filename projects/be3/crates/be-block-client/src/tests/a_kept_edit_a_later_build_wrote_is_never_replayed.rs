use super::*;

use be_block_content::ChildChange;

use crate::{KeptCarried, KeptChange, KeptEdit, OpenEdits};

/// Kept edits are be-wasm-schema's bytes, sealed: they open as they were kept. One a later
/// build kept (an edit, or a change in one), which this build cannot replay, makes the block's
/// kept edits not open, so the host sets them aside, never given to a replica to send, and kept
/// there however many are set aside after, for a build that reads them.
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
        KeptEdit::Change(KeptChange::Child(ChildChange::Reorder {
            block: Uuid::from_u128(2),
            after: None,
            was: None,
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

    // Variant 99 of a kept edit, which this build does not know.
    let mut w = be_wasm_schema::Writer::new();
    w.message(be_wasm_schema::Key::new(1), |w| {
        w.empty(be_wasm_schema::Key::new(99));
        Ok(())
    })
    .unwrap();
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

    // A change only a later build knows, inside a change: variant 99 inside variant 2.
    let mut w = be_wasm_schema::Writer::new();
    w.message(be_wasm_schema::Key::new(1), |w| {
        w.message(be_wasm_schema::Key::new(2), |w| {
            w.empty(be_wasm_schema::Key::new(99));
            Ok(())
        })
    })
    .unwrap();
    let later_change: KeptEdit = be_wasm_schema::decode(&w.into_bytes()).unwrap();
    assert!(matches!(
        later_change,
        KeptEdit::Change(KeptChange::Later(_))
    ));
    assert!(later_change.is_later());

    // Set aside, the later build's edits stay kept, unread, through more set-asides.
    owner.set_aside_open_edits(block).unwrap();
    let first = owner.set_aside_of(block)[0].id;
    for _ in 0..crate::SetAside::KEPT {
        owner
            .keep_open_edits(
                block,
                OpenEdits::default(),
                vec![(1, later_change.clone())],
                Vec::new(),
                true,
                Vec::new(),
            )
            .await
            .unwrap();
        owner.set_aside_open_edits(block).unwrap();
    }
    assert!(
        owner.read_set_aside().is_empty(),
        "a later build's edits do not read"
    );
    let aside = owner.set_aside_of(block);
    assert_eq!(aside.len(), crate::SetAside::KEPT + 1);
    assert!(
        aside
            .iter()
            .any(|entry| entry.id == first && entry.kept.is_some()),
        "the first set aside was dropped or told read"
    );

    harness.stop().await;
}
