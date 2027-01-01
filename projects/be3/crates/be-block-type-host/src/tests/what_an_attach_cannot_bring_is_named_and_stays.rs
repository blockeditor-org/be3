use be_block_client::{KeptEdit, OpenEdits};
use be_block_protocol::{KeyKind, KeyRow, KeySet};
use fleet::attaching::*;

use super::*;
use crate::attach::{Arrives, Why};

/// A file that doesn't open and one that says nothing of itself, each with what lies in it, one
/// whose last words were never saved, those whose last words don't read, set aside or not, and one
/// the server doesn't say true of stay, told by name where they have one: the rest goes, and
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
        let [aside, typed, planted] =
            ["aside", "typed", "planted"].map(|name| text(local, name, BlockParent::Root));
        let (aside, typed, planted) = (aside.await, typed.await, planted.await);
        for block in [draft, aside, typed] {
            let frame = KeptEdit::Frame {
                editor: 1,
                bytes: vec![1],
            };
            let kept = local.keep_open_edits(
                block,
                OpenEdits::default(),
                vec![(1, frame)],
                Vec::new(),
                true,
                Vec::new(),
            );
            kept.await.expect("it is kept");
        }
        let set = local.set_aside_open_edits(aside);
        set.expect("it is set aside");
        let gone = text(local, "gone", BlockParent::Root).await;
        text(local, "in what is gone", BlockParent::Block(gone)).await;
        (gone, plan, typed, planted)
    });
    let (gone, plan, typed, planted) = made.expect("a local account waits for no network");
    // `Table::Summary` and `Table::OpenEdits`.
    device.damage(15, gone);
    device.damage(20, typed);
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
        let key = accounts.local.keys().keys_of(planted, KeyKind::Data)[0].id;
        accounts.online.keys().absorb(KeySet {
            keys: vec![KeyRow {
                id: key,
                block: my_files(&accounts.online),
                kind: KeyKind::Data,
                epoch: 9,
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
        row("aside", Arrives::Stays(Why::SetAside), 1),
        row("draft", Arrives::Stays(Why::Unsaved), 1),
        row("plan", Arrives::Stays(Why::Unread), 2),
        row("planted", Arrives::Stays(Why::Forged), 1),
        row("typed", Arrives::Stays(Why::Unread), 1),
    ];
    let [work, aside] = ["Work", "aside"].map(|name| row(name, Arrives::Workspace, 1));
    let mut all = [&stays[..], &[work, aside]].concat();
    all.sort_by_key(|(name, arrives, _)| (name.clone(), matches!(arrives, Arrives::Stays(_))));
    assert_eq!(first, all);
    assert_eq!(then, stays);
    assert_eq!(
        device.elsewhere(files),
        ["My files", "Unfiled", "Work", "aside: aside"]
    );
}
