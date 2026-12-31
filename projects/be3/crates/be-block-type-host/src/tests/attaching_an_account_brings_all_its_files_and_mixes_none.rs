use fleet::attaching::*;

use super::*;
use crate::attach::Arrives;

/// Where the account has files of its own, those of My files and Unfiled come into a workspace
/// beside it, and what is told before is what is there after.
#[test]
fn attaching_an_account_brings_all_its_files_and_mixes_none() {
    let mut device = Attaching::new();
    let before = device.elsewhere(async |online| {
        make_own(online).await;
        let theirs = text(online, "theirs", BlockParent::Block(my_files(online))).await;
        list(online, my_files(online), &[theirs]).await;
        files(online).await
    });
    let told = device.run(async |accounts| {
        let local = &accounts.local;
        make_own(local).await;
        let mine = BlockParent::Block(my_files(local));
        let filed = text(local, "filed", mine).await;
        text(local, "thrown away", mine).await;
        list(local, my_files(local), &[filed]).await;
        text(local, "loose", BlockParent::Block(unfiled(local))).await;
        let work = workspace(local, "Work").await;
        let plan = text(local, "plan", BlockParent::Block(work)).await;
        text(local, "a note of the plan", BlockParent::Block(plan)).await;
        list(local, work, &[plan]).await;
        text(local, "deleted", BlockParent::Detached).await;
        // The account has settings of its own.
        let settings = be_block::organization_settings(local.organization());
        let kind = be_block_graph::SETTINGS_TYPE;
        let metadata = Default::default();
        let made = local.create_block(settings, kind, BlockParent::Root, &metadata, false);
        made.await.expect("the settings are made");

        let survey = accounts.survey().await;
        let told = rows(&survey);
        assert!(!survey.stopped());
        assert!(survey.rows.iter().all(|row| row.bytes > 0));
        let again = files(&accounts.online).await;
        accounts.attach().await;
        (told, again)
    });
    let (told, untouched) = told.expect("the network carries all");
    assert_eq!(untouched, before, "comparing sends nothing");
    assert_eq!(
        told,
        [
            row(FILES_FROM, Arrives::MyFiles { own: false }, 3),
            row("Work", Arrives::Workspace, 3),
            row("deleted", Arrives::Deleted, 1),
        ]
    );
    let after = device.elsewhere(files);
    let come: Vec<&str> = (after.iter().filter(|file| !before.contains(file)))
        .map(String::as_str)
        .collect();
    assert_eq!(
        come,
        [
            "Deleted/deleted: deleted",
            "Files from Laptop",
            "Files from Laptop/Unfiled",
            "Files from Laptop/Unfiled/loose: loose",
            "Files from Laptop/filed: filed",
            "Files from Laptop/thrown away: thrown away (in the trash)",
            "Work",
            "Work/plan/a note of the plan: a note of the plan",
            "Work/plan: plan",
        ]
    );
    assert_eq!(after.len(), before.len() + come.len(), "{after:#?}");
}
