use be_block_client::{KeptEdit, OpenEdits};
use be_block_protocol::{KeyKind, KeyRow, KeySet};
use fleet::attaching::*;

use super::*;
use crate::attach::{Arrives, Why};

/// A file that doesn't open and one that says nothing of itself, each with what lies in it, and one
/// whose last words were never saved stay, told by name where they have one: the rest goes, and
/// compared again they alone are told.
#[test]
fn what_an_attach_cannot_bring_is_named_and_stays() {
    let mut device = Attaching::new();
    device.elsewhere(make_own);
    let made = device.run(async |accounts| {
        let local = &accounts.local;
        let work = workspace(local, "Work").await;
        let [plan, draft] =
            ["plan", "draft"].map(|name| text(local, name, BlockParent::Block(work)));
        let (plan, draft) = (plan.await, draft.await);
        text(local, "a note of the plan", BlockParent::Block(plan)).await;
        list(local, work, &[plan, draft]).await;
        let typed = KeptEdit::Frame {
            editor: 1,
            bytes: vec![1],
        };
        let kept = local.keep_open_edits(
            draft,
            OpenEdits::default(),
            vec![(1, typed)],
            Vec::new(),
            true,
            Vec::new(),
        );
        kept.await.expect("it is kept");
        let gone = text(local, "gone", BlockParent::Root).await;
        text(local, "in what is gone", BlockParent::Block(gone)).await;
        (gone, plan)
    });
    let (gone, plan) = made.expect("a local account waits for no network");
    device.damage_summary(gone);
    let told = device.run(async |accounts| {
        // A key of the plan this device doesn't hold.
        accounts.local.keys().record(&KeySet {
            keys: vec![KeyRow {
                id: Uuid::new_v4(),
                block: plan,
                kind: KeyKind::Data,
                epoch: 2,
            }],
            wrapped: Vec::new(),
        });
        let first = rows(&accounts.survey().await);
        accounts.attach().await;
        [first, rows(&accounts.survey().await)]
    });
    let [first, then] = told.expect("the network carries all");
    let stays = [
        (None, Arrives::Stays(Why::Unread), 2),
        row("draft", Arrives::Stays(Why::Unsaved), 1),
        row("plan", Arrives::Stays(Why::Unread), 2),
    ];
    let work = row("Work", Arrives::Workspace, 1);
    assert_eq!(first, [&stays[..1], &[work], &stays[1..]].concat());
    assert_eq!(then, stays);
    assert_eq!(device.elsewhere(files), ["My files", "Unfiled", "Work"]);
}
