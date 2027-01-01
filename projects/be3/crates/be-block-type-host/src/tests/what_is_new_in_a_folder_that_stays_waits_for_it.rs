use be_block_client::{KeptEdit, OpenEdits};
use fleet::attaching::*;

use super::*;
use crate::attach::{Arrives, Why};

/// A workspace on both sides that stays, as it holds an edit that was never saved, keeps the file
/// made in it since, which nothing on the server would list: both go once it is saved. A file in
/// it that is on both sides goes by itself.
#[test]
fn what_is_new_in_a_folder_that_stays_waits_for_it() {
    let mut device = Attaching::new();
    device.elsewhere(make_own);
    let told = device.run(async |accounts| {
        let local = &accounts.local;
        let work = workspace(local, "Work").await;
        let plan = text(local, "plan", BlockParent::Block(work)).await;
        list(local, work, &[plan]).await;
        accounts.attach().await;

        let local = &accounts.local;
        write(local, plan, "changed").await;
        let new = text(local, "new", BlockParent::Block(work)).await;
        text(local, "a note of the new", BlockParent::Block(new)).await;
        list(local, work, &[plan, new]).await;
        let frame = KeptEdit::Frame {
            editor: 1,
            bytes: vec![1],
        };
        let kept = local.keep_open_edits(
            work,
            OpenEdits::default(),
            vec![(1, frame)],
            Vec::new(),
            true,
            Vec::new(),
        );
        kept.await.expect("it is kept");
        let unsaved = rows(&accounts.survey().await);
        accounts.attach().await;
        let there = files(&accounts.online).await;

        let gone = vec![1];
        let kept = accounts.local.keep_open_edits(
            work,
            OpenEdits::default(),
            Vec::new(),
            gone,
            false,
            Vec::new(),
        );
        kept.await.expect("it is kept no more");
        let saved = rows(&accounts.survey().await);
        accounts.attach().await;
        (unsaved, there, saved, work)
    });
    let (unsaved, there, saved, work) = told.expect("the network carries all");
    assert_eq!(
        unsaved,
        [
            row("Work", Arrives::Stays(Why::Unsaved), 3),
            row("plan", Arrives::Changed, 1),
        ]
    );
    assert_eq!(there, ["My files", "Unfiled", "Work", "Work/plan: changed"]);
    assert_eq!(
        saved,
        [
            row("Work", Arrives::Changed, 1),
            row("new", Arrives::Added { inside: work }, 2),
        ]
    );
    assert_eq!(
        device.elsewhere(files),
        [
            "My files",
            "Unfiled",
            "Work",
            "Work/new/a note of the new: a note of the new",
            "Work/new: new",
            "Work/plan: changed",
        ]
    );
}
