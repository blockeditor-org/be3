use fleet::attaching::*;

use super::*;
use crate::attach::Arrives;

/// My files that hold nothing take those of the local account, and take what it adds later; what
/// is on both sides is told as changed, and what is new below the block it lies in.
#[test]
fn an_account_attached_again_brings_what_is_new_where_it_lies() {
    let mut device = Attaching::new();
    device.elsewhere(make_own);
    let made = device.run(async |accounts| {
        let local = &accounts.local;
        make_own(local).await;
        let filed = text(local, "filed", BlockParent::Block(my_files(local))).await;
        list(local, my_files(local), &[filed]).await;
        text(local, "loose", BlockParent::Block(unfiled(local))).await;
        let work = workspace(local, "Work").await;
        let survey = accounts.survey().await;
        assert_eq!(
            rows(&survey),
            [
                (None, Arrives::MyFiles { own: true }, 2),
                row("Work", Arrives::Workspace, 1),
            ]
        );
        accounts.attach().await;
        (filed, work)
    });
    let (filed, work) = made.expect("the network carries all");
    device.elsewhere(async |online| {
        let theirs = text(online, "theirs", BlockParent::Block(my_files(online))).await;
        list(online, my_files(online), &[filed, theirs]).await;
    });
    let told = device.run(async |accounts| {
        let local = &accounts.local;
        write(local, filed, "filed and changed").await;
        let more = text(local, "more", BlockParent::Block(my_files(local))).await;
        list(local, my_files(local), &[filed, more]).await;
        let plan = text(local, "plan", BlockParent::Block(work)).await;
        text(local, "a note of the plan", BlockParent::Block(plan)).await;
        list(local, work, &[plan]).await;
        let told = rows(&accounts.survey().await);
        accounts.attach().await;
        told
    });
    assert_eq!(
        told.expect("the network carries all"),
        [
            (None, Arrives::MyFiles { own: true }, 1),
            row("Work", Arrives::Changed, 1),
            row("filed", Arrives::Changed, 1),
            row(
                "plan",
                Arrives::Added {
                    inside: work,
                    by: None,
                },
                2
            ),
        ]
    );
    assert_eq!(
        device.elsewhere(files),
        [
            "My files",
            "My files/filed: filed and changed",
            "My files/more: more",
            "My files/theirs: theirs",
            "Unfiled",
            "Unfiled/loose: loose",
            "Work",
            "Work/plan/a note of the plan: a note of the plan",
            "Work/plan: plan",
        ]
    );
}
